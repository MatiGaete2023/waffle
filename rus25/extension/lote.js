'use strict';
let sesion,contexto,filas=[],cola=[],enCurso=false,detener=false,finalizada=false;

const evidencia=new Map(),aprobadas=new Set();
const estados={pendiente:'Pendiente',hoy:'Revisión de hoy',excluida:'Excluida',duplicado:'Texto ya existente',
  incierta:'Intento sin confirmar',confirmada:'Confirmada · TT 1',error:'Revisar lectura'};
function aviso(s,clase=''){$('aviso').textContent=s;$('aviso').className=clase}
function nodo(tag,s){const x=document.createElement(tag);x.textContent=s;return x}
function boton(s,fn){const b=nodo('button',s);b.className='sec';b.onclick=fn;return b}
function confirmar(titulo,detalle,accion){
  const d=$('dialogo');
  $('titulo').textContent=titulo;$('detalle').textContent=detalle;$('aceptar').textContent=accion;
  return new Promise(resolve=>{
    const resolver=ok=>{d.close();resolve(ok)};
    $('cancelar').onclick=()=>resolver(false);
    $('aceptar').onclick=()=>resolver(true);
    d.oncancel=()=>resolve(false);
    d.showModal();
  });
}
function estado(x){return x.tipo==='pendiente'?sesion.estado(x.r.n):x.tipo}
function limpiarVista(){
  contexto=null;filas=[];cola=[];evidencia.clear();aprobadas.clear();
  $('autorizar').checked=false;$('buscar').value='';$('filtro').value='';
  $('items').replaceChildren();$('historial').replaceChildren();$('revision').hidden=$('vista').hidden=true;
}
function verTotales(){
  $('general').hidden=$('cierre').hidden=!sesion;
  if(!sesion)return;
  const c=sesion.conteo();
  $('totales').replaceChildren();
  for(const [k,v] of Object.entries({Libro:c.total,'AP de origen':c.previa,Confirmadas:c.confirmada,
    Pendientes:c.pendiente,Excluidas:c.excluida,'Revisión hoy':c.hoy,Duplicadas:c.duplicado,'Por resolver':c.incierta+c.error})){
    const x=nodo('span',k);x.prepend(nodo('b',v));$('totales').append(x);
  }
  $('estado').textContent=c.confirmada+' nuevas marcas TT en este libro';
  $('exportar').textContent=finalizada?'Volver a descargar':'Finalizar y descargar Excel';
  $('grupos').replaceChildren();
  for(const g of sesion.grupos.values()){
    const a=sesion.conteo(g.ns);
    $('grupos').append(nodo('div',g.label+' · '+a.total+' filas · '+a.previa+' AP ocupadas · '+a.pendiente+' pendientes · '+
      a.confirmada+' confirmadas · '+a.excluida+' excluidas · '+a.hoy+' de hoy · '+(a.duplicado+a.incierta+a.error)+' por revisar'));
  }
}
function visible(x){
  const q=R25.norm($('buscar').value),f=$('filtro').value,{r}=x;
  return (!f||estado(x)===f)&&(!q||R25.norm([r.rit,r.name,r.program].join(' ')).includes(q));
}
function controles(){
  const bloqueo=enCurso||finalizada||sesion?.emergencia;
  const g=sesion?.grupos.get($('grupo').value);
  $('elegirLibro').disabled=$('libro').disabled=enCurso||!!sesion?.emergencia;
  $('cruzar').disabled=enCurso||!sesion||!!sesion.emergencia;
  $('grupo').disabled=enCurso||!sesion||!!sesion.emergencia;
  $('ir').disabled=enCurso||!g?.mod||$('grupo').value==='?'||!!sesion?.emergencia;
  $('cerrar').disabled=enCurso;
  $('releer').hidden=!sesion?.verificacion||!!sesion?.emergencia;
  $('releer').disabled=enCurso;
  $('exportar').disabled=enCurso||!sesion;
  for(const el of document.querySelectorAll('#vista button,#vista input,#vista select,#revision button,#revision input'))el.disabled=!!bloqueo;
  $('iniciar').disabled=bloqueo||!cola.length||!$('autorizar').checked;
  $('iniciar').textContent='Registrar seleccionadas ('+cola.length+')';
  $('analizar').disabled=bloqueo||!cola.length;
  $('aprobar').textContent='Aprobar y registrar ('+aprobadas.size+')';
  $('aprobar').disabled=bloqueo||!aprobadas.size;
  $('detener').disabled=detener;
}
function revision(){
  const xs=filas.filter(x=>['hoy','duplicado','error'].includes(estado(x))&&x.tipo==='pendiente');
  $('revision').hidden=!xs.length;
  $('historial').replaceChildren();
  for(const x of xs){
    const {r}=x,m=evidencia.get(r.n),art=nodo('article',''),titulo=nodo('label',r.rit+' · '+r.name+' · '+estados[estado(x)]);
    if(estado(x)==='hoy'&&m?.tipo==='hoy'){
      const b=document.createElement('input');b.type='checkbox';b.checked=aprobadas.has(r.n);
      b.onchange=()=>{if(b.checked)aprobadas.add(r.n);else aprobadas.delete(r.n);controles()};
      titulo.prepend(b);
    }
    art.append(titulo);
    if(!m)art.append(nodo('p','Relee la ficha para consultar la evidencia.'));
    else{
      if(m.motivo)art.append(nodo('p',m.motivo));
      for(const h of m.evidencia||[])art.append(nodo('p',h.date+' · '+h.author+' · '+h.stage+' · '+h.kind+'\n'+h.text));
      if(m.tribunal?.length)art.append(nodo('p','Actividad del tribunal hoy · '+m.tribunal.join(', ')));
    }
    art.append(nodo('blockquote','Excel · '+r.text));
    if(estado(x)==='hoy')art.append(boton('Excluir',()=>cambiar([x],true)));
    $('historial').append(art);
  }
}
function pintar(){
  verTotales();
  if(!contexto){controles();return}
  const {v}=contexto;
  $('vista').hidden=false;
  $('contexto').textContent=v.courtLabel+' · '+R25.modalidades[v.mod]+' · '+filas.length+' en pantalla'+(v.filtros.length?' · Filtros activos · '+v.filtros.join(', '):'');
  cola=filas.filter(x=>estado(x)==='pendiente').map(x=>x.r);
  const num=k=>filas.filter(x=>estado(x)===k).length;
  $('resumen').textContent=cola.length+' para registrar · '+num('tt')+' con AP ocupada · '+num('ausente')+' sin coincidencia · '+
    num('confirmada')+' confirmadas · '+num('excluida')+' excluidas · '+num('hoy')+' de hoy · '+(num('error')+num('incierta')+num('duplicado'))+' por revisar';
  const fuera=filas.filter(x=>!visible(x)&&estado(x)==='pendiente').length;
  $('seleccion').textContent=fuera?'Se incluyen '+fuera+' seleccionadas fuera del filtro.':'Las filas ocultas del Excel se incluyen y llevan un asterisco.';
  const scroll=$('items').closest('.tabla').scrollTop;
  $('items').replaceChildren();
  for(const x of filas){
    const {r}=x,k=estado(x),row=document.createElement('tr'),a=Array.from({length:5},()=>document.createElement('td'));
    row.append(...a);row.hidden=!visible(x);row.className=k==='confirmada'?'ok':k;row.dataset.fila=r.n;
    if(['pendiente','excluida'].includes(k)){
      const b=document.createElement('input');b.type='checkbox';b.checked=k==='pendiente';
      b.setAttribute('aria-label','Incluir fila '+r.n);b.onchange=()=>cambiar([x],!b.checked);
      a[0].append(b);
    }
    a[1].textContent=r.n+(r.oculta?' *':'');
    const det=nodo('details','');
    det.append(nodo('summary',r.rit+' · '+r.name),nodo('p',r.program+'\n'+(r.text||x.motivo||'')));
    if(k==='pendiente')det.append(boton('Comprobar sin escribir',()=>lanzar('leer',[r])),boton('Registrar solo esta',()=>lanzar('individual',[r])));
    a[2].append(det);
    a[3].textContent=r.due.split('-').reverse().join('/');
    const ev=evidencia.get(r.n);
    a[4].textContent=x.motivo||ev?.motivo||(ev?.tipo==='limpia'&&k==='pendiente'?'Revisada · pendiente':estados[k]);
    if(ev?.tribunal?.length)a[4].append(nodo('div','Actividad tribunal hoy'));
    $('items').append(row);
  }
  $('items').closest('.tabla').scrollTop=scroll;
  revision();controles();
}
async function tarea(fn){
  if(enCurso)return;
  enCurso=true;detener=false;$('autorizar').checked=false;controles();
  try{await exclusiva(fn)}
  catch(e){aviso(e.message,'error')}
  finally{enCurso=false;$('detener').hidden=$('avance').hidden=true;pintar()}
}
async function cargarVista(grupo){
  limpiarVista();
  aviso(grupo?'Buscando en SITFA…':'Comprobando la página actual…');
  const ctx=await capturar(grupo);
  const candidatas=R25.cruzar(ctx.v.data,sesion.libro.completas);
  await sesion.revisarReservas(candidatas.filter(x=>x.tipo==='pendiente').map(x=>x.r));
  contexto=ctx;filas=candidatas;
  const grupoActual=ctx.v.court+'|'+ctx.v.mod;
  $('grupo').value=sesion.grupos.has(grupoActual)?grupoActual:'';
  aviso((sesion.token||sesion.marcas.size?'Avance local recuperado. ':'')+'Pulsa un nombre para leer el texto o registrar solo esa fila. Los avisos de hoy se apartarán para revisión.');
}
function cambiar(xs,excluida){
  if(!xs.length||enCurso)return;
  return tarea(async()=>{
    aprobadas.clear();
    await sesion.guardar(xs.map(x=>[x.r.n,{excluida}]));
    aviso(excluida?'Exclusión guardada. La fila conservará AP vacía.':'Selección actualizada.');
  });
}
$('elegirLibro').onclick=()=>$('libro').click();
$('libro').onchange=async()=>{
  const file=$('libro').files[0];
  if(!file)return;
  $('libro').value='';
  if(sesion&&!finalizada&&!await confirmar('Cambiar de libro','Se conservará el avance local. Vuelve a elegir el archivo original para recuperarlo.','Cambiar'))return;
  await tarea(async()=>{
    limpiarVista();
    const nueva=await Sesion.abrir(file);
    sesion=nueva;finalizada=false;
    $('libro').title=file.name;$('nombre').textContent=file.name;
    $('grupo').replaceChildren(new Option('Elige tribunal y modalidad',''));
    for(const [id,g] of sesion.grupos){
      const o=new Option(g.label+' · '+g.ns.length+' en Excel',id);o.disabled=id==='?';$('grupo').add(o);
    }
    await cargarVista();
  });
};
$('cruzar').onclick=()=>tarea(async()=>{
  await sesion.vigente();
  finalizada=false;
  await cargarVista();
});
$('grupo').onchange=()=>{
  limpiarVista();pintar();
  aviso('Pulsa Ir a SITFA para buscar esa combinación o Actualizar cruce para usar la página abierta.');
};
$('ir').onclick=()=>tarea(async()=>{
  await sesion.vigente();finalizada=false;
  await cargarVista(sesion.grupos.get($('grupo').value));
});
$('todas').onclick=()=>cambiar(filas.filter(x=>visible(x)&&estado(x)==='excluida'),false);
$('ninguna').onclick=()=>cambiar(filas.filter(x=>visible(x)&&estado(x)==='pendiente'),true);
$('buscar').oninput=$('filtro').onchange=()=>{$('autorizar').checked=false;pintar()};
$('autorizar').onchange=controles;
$('elegir').onclick=()=>{
  aprobadas.clear();
  for(const x of filas)if(estado(x)==='hoy'&&evidencia.get(x.r.n)?.tipo==='hoy')aprobadas.add(x.r.n);
  revision();controles();
};

async function lanzar(modo,rows){
  if(enCurso||!rows.length||finalizada||!contexto)return;
  if(modo==='lote'&&!$('autorizar').checked)return;
  const trabajo=rows.map(r=>Object.freeze({r,revision:modo==='aprobar'?evidencia.get(r.n):null}));
  if(['aprobar','individual'].includes(modo)){
    const resumen=rows.map(r=>'Fila '+r.n+' · '+r.rit+' · '+r.name+'\n'+r.text).join('\n\n');
    if(!await confirmar('Autorizar '+rows.length+' altas en RUS',resumen+'\n\nConfirmo las gestiones. Realizada, sin envío al tribunal.','Registrar en RUS'))return;
  }
  await tarea(async()=>{
    aprobadas.clear();
    $('avance').hidden=$('detener').hidden=false;
    $('avance').max=rows.length;$('avance').value=0;
    let altas=0,hoy=0,actual=0;
    try{
      await procesar(sesion,contexto,trabajo,modo,()=>detener,(i,r,res)=>{
        if(res.estado==='activa'){
          aviso('Fila '+r.n+' · '+(i+1)+' de '+rows.length+' · Mantén abierto el panel.');
          const tr=$('items').querySelector('[data-fila="'+r.n+'"]');
          tr.className='activa';tr.cells[4].textContent='En proceso';tr.scrollIntoView({block:'nearest'});return;
        }
        if(res.antes)evidencia.set(r.n,res.antes);else evidencia.delete(r.n);
        if(res.estado==='confirmada')altas++;
        if(res.estado==='hoy')hoy++;
        if(res.estado!=='detenida')actual++;
        $('avance').value=actual;
        verTotales();
        const tr=$('items').querySelector('[data-fila="'+r.n+'"]');
        tr.className=res.estado==='confirmada'?'ok':res.estado;
        tr.cells[4].textContent=estados[sesion.estado(r.n)];
      });
      aviso((detener?'Proceso detenido. ':'Proceso finalizado. ')+actual+' revisadas · '+altas+' altas · '+hoy+' requieren aprobación. El avance se conserva hasta finalizar.',hoy?'':'ok');
    }catch(e){
      limpiarVista();
      if(sesion.emergencia)throw e;
      throw Error(e.message+' Comprueba SITFA y actualiza el cruce. Las marcas confirmadas se conservan.');
    }
  });
}
$('iniciar').onclick=()=>lanzar('lote',cola);
$('analizar').onclick=()=>lanzar('leer',cola);
$('aprobar').onclick=()=>lanzar('aprobar',filas.filter(x=>estado(x)==='hoy'&&aprobadas.has(x.r.n)).map(x=>x.r));
$('refrescar').onclick=()=>lanzar('leer',filas.filter(x=>x.tipo==='pendiente'&&['hoy','duplicado','error'].includes(estado(x))).map(x=>x.r));
$('detener').onclick=()=>{detener=true;$('detener').disabled=true;aviso('Se resolverá el intento en curso antes de detener el proceso.')};
$('exportar').onclick=async()=>{
  if(enCurso||!sesion)return;
  const c=sesion.conteo(),faltan=c.total-c.previa-c.confirmada;
  if(!finalizada&&!await confirmar('Finalizar este trabajo',c.confirmada+' marcas nuevas · '+c.previa+' AP ya ocupadas.\nConservarán AP vacía '+faltan+' filas. Pendientes '+c.pendiente+', excluidas '+c.excluida+', en revisión '+c.hoy+', duplicadas '+c.duplicado+', inciertas '+c.incierta+', con error '+c.error+'.\n\nLa copia incorpora solo las altas confirmadas.','Descargar consolidado'))return;
  await tarea(async()=>{
    if(!sesion.emergencia)await sesion.vigente();
    const copia=await sesion.libro.copia(new Set(sesion.marcas));
    descargar(copia);finalizada=true;aprobadas.clear();
    aviso('Descarga solicitada. Comprueba el archivo en Descargas. Para seguir trabajando pulsa Actualizar cruce.','ok');
  });
};
$('releer').onclick=()=>tarea(async()=>{
  await volverALeer(sesion);
  finalizada=false;
  aviso('Alta confirmada en la respuesta original. Cierra la bitácora con la X.','ok');
});
$('cerrar').onclick=async()=>{
  if(!await confirmar('Cerrar trabajo','Comprueba que descargaste la copia. El avance local se recupera con el mismo archivo original. Se cerrará el panel, no SITFA.','Cerrar panel'))return;
  limpiarVista();sesion=null;window.close();
};
window.addEventListener('beforeunload',e=>{if(enCurso){e.preventDefault();e.returnValue=true}});
controles();
