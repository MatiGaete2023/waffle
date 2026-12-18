'use strict';
// Solo el panel coordina el lote. Una reserva por ingreso/vencimiento, sin reintentos de escritura.
const inicio='https://familia.pjud.cl/SITFAWEB/',ruta=inicio+'IrPopUpInformesAccion.do',resultado=inicio+'InformesDAction.do';
const pausa=ms=>new Promise(resolve=>setTimeout(resolve,ms));
function destino(r){
  // Mismos argumentos y orden que ShowObservaciones en la página del listado.
  check(/^[01]$/.test(r.flag),'Indicador de ingreso inválido');
  return ruta+'?'+new URLSearchParams({tipo_popUp:'13',CRR_IdCausa:r.cause,COD_Tribunal:r.court,
    TIP_Consulta:r.mod,ID_Ingreso:r.entry,COD_Etapa:'4',FLG_MejorNinez:r.flag});
}
async function esperarFicha(id,url,anterior){
  const limite=Date.now()+30000;
  while(Date.now()<limite){
    const t=await chrome.tabs.get(id);
    if(t.status==='complete'&&t.url&&t.url!=='about:blank'){
      if(anterior&&t.url===url){await pausa(220);continue}
      const u=new URL(t.url);
      check(anterior?u.origin+u.pathname===resultado:t.url===url,'La sesión o la dirección de la ficha cambió.');
      const fichas=(await detectar(id)).filter(d=>d.kind==='ficha');
      check(fichas.length===1,'No se encontró una bitácora válida. Comprueba la sesión.');
      const doc=fichas[0];
      if(!anterior||doc.documentIds[0]!==anterior.documentIds[0])return doc;
    }
    await pausa(220);
  }
  throw Error('SITFA no completó la navegación en 30 segundos.');
}

// Cada búsqueda invalida la vista anterior, incluso si se vuelve al mismo grupo.
async function capturar(grupo){
  const docs=(await detectar(tab)).filter(d=>['listado','consulta'].includes(d.kind));
  check(docs.length===1,'Abre una sola vista de Informes en la pestaña vinculada.');
  let doc=docs[0];
  if(grupo){
    check(!(await fichas()).length,'Cierra las bitácoras abiertas antes de cambiar de vista.');
    try{await ejecutar(doc,'buscar',{court:grupo.court,mod:grupo.mod})}
    catch(e){
      if(!/document|frame|navigation|página cambió|context invalidated/i.test(e.message))throw e;
    }
    const limite=Date.now()+30000;
    while(true){
      check(Date.now()<limite,'No se verificó un resultado nuevo. Usa la búsqueda manual y Actualizar cruce.');
      await pausa(350);
      let nuevos;
      try{nuevos=(await detectar(tab)).filter(d=>d.kind==='listado'||d.kind==='consulta')}catch{continue}
      if(!nuevos.length)continue;
      check(nuevos.length===1,'Más de una vista de Informes.');
      if(nuevos[0].documentIds[0]!==doc.documentIds[0]&&nuevos[0].kind==='listado'){
        doc=nuevos[0];break;
      }
    }
  }
  check(doc.kind==='listado','Elige tribunal y modalidad y pulsa Ir a SITFA o Buscar medida.');
  const v=await ejecutar(doc,'vista');
  if(grupo)check(v.court===grupo.court&&v.mod===grupo.mod&&v.programa==='-1'&&!v.filtros.length,
    'El resultado no corresponde a la consulta solicitada. Comprueba los filtros.');
  return {doc,v,firma:await hash(JSON.stringify(v))};
}
async function comprobarVista(ctx){
  const actual=await ejecutar(ctx.doc,'vista');
  check(await hash(JSON.stringify(actual))===ctx.firma,'El listado cambió. Actualiza el cruce.');
}
async function procesarFila(s,ctx,r,revision,soloLeer,parar){
  await comprobarVista(ctx);
  if(parar())return {estado:'detenida'};
  const url=destino(r);
  const t=await chrome.tabs.create({url,active:false});
  let cerrar=false,reservando=false;
  try{
    const doc=await esperarFicha(t.id,url);
    const antes=await ejecutar(doc,'inspeccionar',r);
    const apartar=async estado=>{
      await s.guardar([[r.n,{estado}]]);
      cerrar=true;
      return {estado,antes};
    };
    if(['duplicado','error'].includes(antes.tipo))return apartar(antes.tipo);
    if(revision){
      const coincide=revision.day===antes.day&&revision.huella===antes.huella&&
        revision.key===r.key&&revision.mod===r.mod&&antes.tipo==='hoy';
      if(!coincide)return apartar(antes.tipo==='hoy'?'hoy':'pendiente');
      antes.aprobacion=revision.huella;
    }else if(antes.tipo==='hoy')return apartar('hoy');
    if(soloLeer)return apartar('pendiente');
    if(parar()){cerrar=true;return {estado:'detenida'}}
    await ejecutar(doc,'preparar',r,antes);
    await comprobarVista(ctx);
    if(parar()){cerrar=true;return {estado:'detenida'}}
    check(antes.day===R25.today(),'Cambió el día. Vuelve a revisar.');
    const intento=await s.reservar(r,antes.day);
    reservando=true;
    // Permitir volver a leer la respuesta de esta misma pestaña sin ejecutar otro clic.
    s.verificacion={r,intento,antes,id:t.id,url,doc};
    let problema='';
    try{await ejecutar(doc,'guardar',r,antes)}catch(e){problema=e.message}
    let recibido;
    try{
      const respuesta=await esperarFicha(t.id,url,doc);
      recibido=await ejecutar(respuesta,'releer',r,antes);
      check(recibido?.id,'No se acreditó el alta.');
    }catch(e){throw Error((problema?problema+' · ':'')+e.message)}
    await s.confirmar(r,intento,recibido.id);
    s.verificacion=null;
    cerrar=true;
    return {estado:'confirmada'};
  }catch(e){
    if(s.emergencia)throw e;
    throw Error((reservando?'Resultado incierto. No repitas el registro. ':'Sin alta. ')+e.message);
  }finally{
    if(cerrar){
      const actual=await chrome.tabs.get(t.id).catch(()=>null);
      if(actual&&(actual.url===url||actual.url===resultado))await chrome.tabs.remove(t.id).catch(()=>{});
    }
  }
}
async function procesar(s,ctx,trabajo,modo,parar,actualizar){
  await s.vigente();
  check(!(await fichas()).length,'Cierra las bitácoras anteriores antes de iniciar.');
  const filas=trabajo.map(x=>x.r);
  if(modo!=='leer')await s.libro.copia(new Set([...s.marcas,...filas.map(r=>r.n)]));
  await comprobarVista(ctx);
  const posibles=R25.cruzar(ctx.v.data,s.libro.completas);
  for(const {r,revision} of trabajo){
    const actual=posibles[r.indice];
    check(actual?.tipo==='pendiente'&&JSON.stringify(actual.r)===JSON.stringify(r),'Selección desactualizada.');
    const estado=s.estado(r.n);
    check(modo==='leer'?['pendiente','hoy','error','duplicado'].includes(estado):
      modo==='aprobar'?estado==='hoy'&&revision?.tipo==='hoy':estado==='pendiente','Vuelve a revisar la selección.');
  }
  for(const [i,{r,revision}] of trabajo.entries()){
    if(parar())break;
    actualizar(i,r,{estado:'activa'});
    try{
      const res=await procesarFila(s,ctx,r,revision,modo==='leer',parar);
      actualizar(i,r,res);
      if(res.estado==='detenida')break;
    }catch(e){throw Error('Fila '+r.n+' · '+e.message)}
    if(i+1<trabajo.length&&!parar())await pausa(400);
  }
}

async function volverALeer(s){
  await s.vigente();
  const {r,intento,antes,id,url,doc}=s.verificacion;
  const registro=(await storeLocal().get(intento.kh))[intento.kh];
  check(registro?.estado==='reservada'&&registro.intento===intento.marca.intento,'La reserva cambió.');
  const actual=await chrome.tabs.get(id);
  check(actual.url===resultado&&actual.status==='complete','No está disponible la respuesta original. No reenvíes el formulario.');
  const respuesta=await esperarFicha(id,url,doc);
  const recibo=await ejecutar(respuesta,'releer',r,antes);
  check(recibo?.id,'No se acreditó una única alta.');
  await s.confirmar(r,intento,recibo.id);
  s.verificacion=null;
}
