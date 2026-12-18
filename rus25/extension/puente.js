'use strict';
const $=k=>document.getElementById(k),{check,hash,validar}=R25;
const tab=Number(new URL(location.href).searchParams.get('tab'));
const js=['reglas.js','formulario.js','navegacion.js','sitfa.js'];
const diario=r=>hash('RUS25-v1|'+r.key+'|'+r.due);
function descargar(file){
  const a=document.createElement('a');
  const url=URL.createObjectURL(file);
  a.href=url;a.download=file.name;document.body.append(a);a.click();a.remove();
  setTimeout(()=>URL.revokeObjectURL(url),60000);
}
async function detectar(tabId){
  const target={tabId,allFrames:true};
  await chrome.scripting.executeScript({target,files:js});
  const frames=await chrome.scripting.executeScript({target,func:()=>globalThis.RusSitfa?.operacion('detectar')});
  return frames.filter(f=>f.result).map(f=>({tabId,documentIds:[f.documentId],kind:f.result}));
}
async function fichas(){
  const tabs=await chrome.tabs.query({url:['https://familia.pjud.cl/SITFAWEB/IrPopUpInformesAccion.do*','https://familia.pjud.cl/SITFAWEB/InformesDAction.do*']});
  const abiertas=[];
  for(const t of tabs){
    check(t.status==='complete','Espera a que termine de cargar SITFA');
    abiertas.push(...(await detectar(t.id)).filter(x=>x.kind==='ficha'));
  }
  return abiertas;
}
async function unica(){
  const a=await fichas();
  check(a.length===1,'Deja abierta solo la bitácora de esta fila. Si se bloqueó la ventana, ábrela desde Obs en SITFA.');
  return a[0];
}
async function ejecutar(dest,cmd,r=null,p=null){
  const target={tabId:dest.tabId,documentIds:dest.documentIds};
  const out=await chrome.scripting.executeScript({target,args:[cmd,r,p],func:async(action,row,before)=>{
    try{return {ok:true,data:await RusSitfa.operacion(action,row,before)}}
    catch(e){return {ok:false,error:e.message}}
  }});
  const res=out[0]?.result;
  check(out.length===1&&res?.ok,res?.error||'La página cambió. Comprueba la bitácora.');
  return res.data;
}
