// Se ejecuta solo a petición del panel, en el mundo aislado de la extensión.
(() => {
'use strict';
const {norm,prog,rut,iso,today,larga,check,validar}=R25;
const origin='https://familia.pjud.cl',post='/SITFAWEB/InformesDAction.do',pop='/SITFAWEB/IrPopUpInformesAccion.do';
const visible=e=>e&&e.getClientRects().length&&getComputedStyle(e).visibility==='visible';
function one(list,err){check(list.length===1,err);return list[0]}
function campo(form,k){
  const e=one([...form.elements].filter(n=>n.name===k),'Campo ausente o repetido · '+k);
  check(form.contains(e)&&!e.disabled,'Campo inactivo · '+k);return e;
}
function fechaVista(valor){
  try{return iso(valor)}catch{return ''}
}
function listado(){
  check(location.origin===origin&&location.pathname===post,'Ruta de listado distinta');
  const f=one([...document.forms].filter(e=>e.name==='InformesPpalForm'),'Formulario de listado ambiguo');
  check(f.method==='post'&&f.action===origin+post,'Destino de listado distinto');
  const t=one([...f.querySelectorAll('#tablaEspera,#tablaInforme,#tablaCumplimiento,#tablaEgresados')].filter(visible),'No hay un solo listado visible');
  check(t.id==='tablaInforme'&&['','tdInforme'].includes(campo(f,'COD_Lengueta').value),'Abre la pestaña Informes');
  const filter=campo(f,'TIP_Informe');
  check(filter.value==='1'&&norm(filter.selectedOptions[0]?.textContent)==='POR VENCER (A 25 DIAS)','Usa Por vencer (a 25 días)');
  const tribunal=campo(f,'COD_Tribunal_sel').value;
  for(const sel of [filter,campo(f,'TIP_Consulta'),campo(f,'COD_Tribunal_sel')]){
    const originales=[...sel.options].filter(o=>o.defaultSelected);
    check(originales.length<=1&&(originales[0]||sel.options[0])===sel.selectedOptions[0],'Filtro modificado. Pulsa Buscar medida y vuelve a cruzar');
  }
  const mod=campo(f,'TIP_Consulta').value;
  check(Object.hasOwn(R25.modalidades,mod)&&/^[1-9]\d*$/.test(tribunal),'Selecciona tribunal y modalidad');
  const courtLabel=campo(f,'COD_Tribunal_sel').selectedOptions[0].textContent.trim();
  const hdr=[...t.rows[0].cells].map(c=>norm(c.textContent).replace(/[. ]/g,''));
  check(['RIT','TRIBUNAL','RUT','NOMBRE','TIPO','DERIVACION'].every((h,i)=>h===hdr[i])&&hdr[11]==='FECVENCIMIENTO'&&hdr[12]==='OBS','Columnas SITFA distintas');
  const found=[];
  for(const row of [...t.rows].slice(1)){
    if(!visible(row))continue;
    const cells=row.cells;
    if(cells.length===1&&t.rows.length===2&&/^(SIN REGISTROS|NO SE ENCONTRARON REGISTROS)\.?$/.test(norm(cells[0].textContent)))continue;
    const link=one([...row.querySelectorAll('[onclick]')].filter(x=>/ShowObservaciones\s*\(/.test(x.getAttribute('onclick'))),'Acceso Obs ausente o ambiguo');
    check(cells[12]?.contains(link)&&visible(link)&&link.tagName==='IMG','Icono Obs inválido');
    const raw=link.getAttribute('onclick').replace(/\s+/g,'');
    const m=/^ShowObservaciones\((\d+),(\d+),'(\d+)',13,4,'([01])'\);?$/.exec(raw);
    check(m&&m[2]===tribunal,'Etapa, ventana o tribunal distinto');
    const val=i=>cells[i].textContent;
    found.push({link,data:{mod,courtLabel,court:tribunal,key:[m[2],m[1],m[3]].join('-'),rit:norm(val(0)),rut:rut(val(2)),name:norm(val(3)),program:prog(val(5)),due:fechaVista(val(11)),flag:m[4]}});
  }
  return found;
}
function match(rows,r){
  const a=one(rows.filter(x=>x.data.key===r.key),'Ingreso ausente o repetido en esta página');
  check(a.data.mod===r.mod&&a.data.flag===r.flag,'Cambió la vista o el acceso a la bitácora. Actualiza el cruce.');
  return a;
}
function ventana(r,lecturaPrevia=null){
  const b=RegistradorObservedForm.bindReal(document,'INFORMES_POR_VENCER');
  const ctx={COD_Tribunal:r.court,CRR_IdCausa:r.cause,ID_Ingreso:r.entry,COD_Etapa:'4',TIP_Consulta:r.mod,tipo_popUp:'13'};
  const q=new URL(location.href).searchParams;
  const inicial=location.pathname===pop;
  // Solo la relectura puede usar la respuesta POST, que pierde la consulta de la URL.
  if(lecturaPrevia){
    check(lecturaPrevia.key===r.key&&lecturaPrevia.mod===r.mod&&lecturaPrevia.popup==='13','Identidad previa de la bitácora distinta');
  }else check(inicial,'Dirección de ficha distinta. Vuelve a abrirla desde Obs.');
  for(const [k,v] of Object.entries(ctx)){
    const input=campo(b.form,k);
    if(inicial||q.has(k))check(q.getAll(k).length===1&&q.get(k)===v,'Dirección de ficha distinta · '+k);
    // Al igual que el lector de Waffle, se admite solo vacío o 13. No alterar el formulario.
    if(k==='tipo_popUp'){
      const tipo=input.value.trim();
      const detalle=/^\d{1,2}$/.test(tipo)?tipo:'otro valor';
      check(input.type==='hidden'&&(tipo===''||tipo===v),'tipo_popUp incompatible · formulario '+detalle+' · se esperaba 13 o vacío');
    }else check(input.type==='hidden'&&input.value===v,'Contexto de la ficha distinto · '+k);
  }
  // La identidad ya se comprobó con los tres identificadores, la etapa, la modalidad y la URL.
  check(b.form.action===origin+post&&!b.create.formTarget&&!b.form.target,'Destino no previsto');
  return b;
}
function historial(table){
  const prefixes=['HOBS_Centro_','HOBS_Tribunal_','HCOD_Estado_','HFUN_Tribunal_','HFLG_Envio_'];
  const values=new Map(),seen=new Set(),rows=[];
  for(const el of document.querySelectorAll('input[name]')){
    if(!prefixes.some(p=>el.name.startsWith(p)))continue;
    check(table.contains(el)&&el.type==='hidden'&&!values.has(el.name),'Metadatos incompletos o ambiguos');
    values.set(el.name,el.value);
  }
  for(const tr of [...table.rows].slice(1)){
    check(tr.cells.length===9,'Historial incompleto');
    const id=one([...new Set([...tr.cells[8].querySelectorAll('img[id]')].map(i=>i.id))],'Identificador histórico ambiguo');
    check(/^[1-9]\d*$/.test(id)&&!seen.has(id)&&prefixes.every(p=>values.has(p+id)),'Historial sin texto completo');
    seen.add(id);
    const [kind,stage,date,author]=[...tr.cells].map(c=>norm(c.textContent));
    const text=values.get(prefixes[0]+id);
    check(text.trim()&&kind&&stage&&date&&author,'Fila de historial incompleta');
    rows.push({id,kind,stage,date,author,text,fechaTribunal:norm(tr.cells[5].textContent),textoTribunal:values.get(prefixes[1]+id),state:values.get(prefixes[2]+id),send:values.get(prefixes[4]+id)});
  }
  check(values.size===rows.length*5&&!document.querySelector('.pagination a,[rel=next],#btnSiguiente:not([disabled])'),'No se acredita la tabla completa');
  return rows;
}
// El pegado de Excel observado termina en CRLF. El DOM puede convertirlo en LF.
// Se tolera solo ese salto final en la lectura. Nunca se cambia el texto a enviar.
const mismoTexto=(x,r)=>x.text===r.text||x.text===r.text+'\n'||x.text===r.text+'\r\n';
function duplicados(rows,r){
  const count=rows.filter(x=>x.stage==='INFORMES'&&mismoTexto(x,r)).length;
  check(count<2,'Posible duplicado. Hay '+count+' entradas de Informes con el mismo texto e identificadores distintos. No vuelvas a grabar.');
}
function sinDuplicado(rows,r){
  duplicados(rows,r);
  check(!rows.some(x=>x.stage==='INFORMES'&&mismoTexto(x,r)),
    'Posible duplicado. Ya figura el mismo texto en Informes. Revisa la bitácora.');
}
function altaUnica(b,r){
  // Envio() de SITFA completa los campos de alta en el onclick. Comprobarlos
  // al recibir submit, antes del envío normal. No construir ni repetir el POST.
  const {form,create}=b;
  const expected={CHK_ObsTribunal:'0',COD_Estado_Detalle_Nuevo:'9',COD_Estado_Detalle:'9',
    id_Obs_centro:r.text,GLS_Observacion:r.text,ID_Observacion:'0',FLG_Valida:'0'};
  let first=true,seen=false,error='';
  const stop=e=>{e.preventDefault();e.stopImmediatePropagation()};
  const click=e=>{
    if(!first){stop(e);return}
    first=false;
  };
  const submit=e=>{
    if(seen||first||e.submitter!==create){stop(e);return}
    seen=true;
    try{
      const now=ventana(r);
      check(now.create===create&&now.form===form&&!now.checkbox.checked&&!now.checkbox.indeterminate,
        'Cambió el destino al guardar');
      for(const [key,v] of Object.entries(expected)){
        check(campo(form,key).value===v,'Dato de envío distinto · '+key);
      }
      check(create.name==='irAccion'&&create.value==='--Nueva obs--','Acción de alta distinta');
    }catch(ex){error=ex.message;stop(e)}
  };
  create.addEventListener('click',click,true);
  form.addEventListener('submit',submit,true);
  create.click();
  check(seen&&!error,error||'No se detectó el envío normal de SITFA. Revisa la bitácora.');
  return true;
}
function contexto(){
  const data=listado().map(x=>x.data);
  const form=document.forms.namedItem('InformesPpalForm');
  const tribunal=campo(form,'COD_Tribunal_sel');
  return {court:tribunal.value,courtLabel:tribunal.selectedOptions[0].textContent.trim(),
    mod:campo(form,'TIP_Consulta').value,programa:form.elements.namedItem('COD_CentroResidencial')?.value||'',
    filtros:globalThis.RusNav?.filtros(form)||[],data};
}
function resumenHistorial(rows){
  return JSON.stringify([...rows].sort((a,b)=>a.id.localeCompare(b.id)));
}
async function operacion(cmd,r,prev){
  check(location.origin===origin,'Dominio ajeno');
  if(cmd==='detectar'){
    if(location.pathname===post&&visible(document.getElementById('tablaInforme')))return 'listado';
    if([pop,post].includes(location.pathname)&&window===top&&document.getElementById('TablaInforme'))return 'ficha';
    if(globalThis.RusNav?.consulta())return 'consulta';
    return null;
  }
  if(cmd==='vista')return contexto();
  if(cmd==='buscar')return RusNav.buscar(r);
  if(cmd==='listar')return listado().map(x=>x.data);
  if(cmd==='releer'){
    const rows=historial(ventana(r,prev).table),nuevas=rows.filter(x=>!prev.ids.includes(x.id));
    duplicados(rows,r);
    check(prev.ids.every(id=>rows.some(x=>x.id===id))&&nuevas.length===1,'No hay una única alta comprobable');
    const x=nuevas[0];
    check(x.send==='0','El historial no confirma el destino administrativo. Comprueba el envío al tribunal.');
    check(x.kind==='ADMINISTRATIVA'&&x.stage==='INFORMES'&&x.state==='9'&&mismoTexto(x,r)&&
      iso(x.date.slice(0,10))===prev.day&&x.author&&x.author!=='---','Alta sin coincidencia exacta');
    check(today()===prev.day,'Cambió el día durante el registro.');
    return {id:x.id};
  }
  validar(r);
  if(cmd==='abrir'||cmd==='contrastar'){
    const x=match(listado(),r);
    if(cmd==='abrir'){x.link.scrollIntoView({block:'center'});x.link.click()}
    return true;
  }
  check(['inspeccionar','preparar','guardar'].includes(cmd),'Acción ajena');
  const b=ventana(r),{editor,state,checkbox,create}=b;
  const rows=historial(b.table),day=today();
  const ids=rows.map(x=>x.id).sort(),base=resumenHistorial(rows);
  const huella=await R25.hash(base);
  const snapshot={ids,day,key:r.key,mod:r.mod,popup:'13',huella};
  const evidencia=[],tribunal=[];
  let duplicado=false;
  for(const x of rows){
    const igual=x.stage==='INFORMES'&&mismoTexto(x,r);
    duplicado||=igual;
    let fecha;
    try{fecha=iso(x.date.split(' ')[0])}catch{
      if(cmd==='inspeccionar')return {...snapshot,tipo:'error',motivo:'Fecha Centro ilegible'};
      throw Error('Fecha Centro ilegible');
    }
    if(fecha===day||igual)evidencia.push(x);
    if(x.fechaTribunal&&x.fechaTribunal!=='---'){
      try{if(iso(x.fechaTribunal.split(' ')[0])===day)tribunal.push(x.fechaTribunal)}catch{}
    }
  }
  const tipo=duplicado?'duplicado':evidencia.length?'hoy':'limpia';
  if(cmd==='inspeccionar'){
    check(location.pathname===pop&&!editor.value,'Abre una ficha nueva sin borradores');
    check(editor.maxLength<0||editor.maxLength>=r.text.length,'Texto demasiado largo');
    return {...snapshot,tipo,evidencia,tribunal};
  }
  sinDuplicado(rows,r);
  check(prev&&prev.key===r.key&&prev.mod===r.mod&&prev.popup==='13'&&prev.huella===huella&&
    prev.day===day&&today()===day&&base===resumenHistorial(historial(b.table)),'Cambió la bitácora o el día');
  if(tipo==='hoy')check(prev.aprobacion===huella,'Falta aprobación de hoy');
  const checkFinal=()=>{
    const now=ventana(r);
    check(['form','table','editor','state','checkbox','create'].every(k=>now[k]===b[k]),'Cambió el formulario');
    check(editor.value===r.text&&state.value==='9'&&!checkbox.checked&&!checkbox.indeterminate,'Revisa texto, estado o destino');
    const current=historial(now.table);sinDuplicado(current,r);
    check(today()===day&&base===resumenHistorial(current),'Cambió el historial');
  };
  if(cmd==='guardar'){
    check(prev&&location.pathname===pop,'Se necesita una ficha nueva y preparada');
    checkFinal();
    return altaUnica(b,r);
  }
  check(location.pathname===pop&&!editor.value,'Abre una ficha nueva sin borradores');
  check(editor.maxLength<0||editor.maxLength>=r.text.length,'Texto demasiado largo');
  check(prev,'Falta inspección previa');
  const cambiar=(el,k,v)=>{
    if(el[k]===v)return;
    el[k]=v;
    for(const event of ['input','change'])el.dispatchEvent(new Event(event,{bubbles:true}));
    check(el[k]===v,'SITFA rechazó un campo');
  };
  cambiar(editor,'value',r.text);
  cambiar(checkbox,'checked',false);
  cambiar(state,'value','9');
  checkFinal();
  return prev;
}
globalThis.RusSitfa={operacion,match};
})();
