const byId=id=>document.getElementById(id);
let running=false,connecting=false,endpoint=null,key=null,frameId=null,busy=false;
const tabId=Number(new URLSearchParams(location.search).get("tab"));
const messages={
  CONNECTION_CODE:"SITFA Lite rechazó el código. Copia el código actual de la ventana que está abierta; cambia al reiniciar o desconectar.",
  EXTENSION_ORIGIN:"SITFA Lite rechazó el origen de la extensión. Actualiza SITFA Lite y recarga la extensión en chrome://extensions.",
  EXTENSION_CHANGED:"SITFA Lite está vinculado a otra copia de la extensión. Pulsa Desconectar en SITFA Lite y usa el nuevo código.",
  LOCAL_UNREACHABLE:"No se pudo contactar con SITFA Lite en este equipo. Comprueba que siga abierto y pega su código actual.",
  LOCAL_TIMEOUT:"SITFA Lite no respondió a tiempo. Comprueba que siga abierto y vuelve a conectar.",
  LOCAL_PROTOCOL:"SITFA Lite y la extensión no completaron el enlace. Actualiza ambos y vuelve a conectar.",
  SITE_ACCESS:"El enlace local funciona, pero Chrome no permite acceder a la pestaña SITFA. Comprueba que siga abierta y que la extensión tenga acceso a familia.pjud.cl. Abre de nuevo la conexión desde esa pestaña.",
  FOLLOWUP_REQUIRED:"El enlace local funciona, pero no se encuentra una pantalla de consulta. Entra a Seguimiento o Informes en la pestaña original de SITFA y vuelve a pulsar Cargar opciones.",
  MULTIPLE_FORMS:"Se encontró más de un formulario de Seguimiento. Abre la conexión desde una pestaña con un solo formulario.",
  SITFA_TASK:"SITFA no respondió como se esperaba. Revisa la sesión y la pantalla de consulta elegida.",
  SCREEN_OPEN:"No se pudo abrir la pantalla elegida en SITFA. Revisa la sesión, entra a una pantalla de consulta y vuelve a Cargar opciones.",
  EVIDENCE_CAPTURE:"No se pudo capturar la consulta vacía. Mantén SITFA abierto en una ventana visible, pulsa de nuevo el icono de la extensión desde SITFA y vuelve a conectar. El lote conserva los archivos guardados.",
  EVIDENCE_OPEN:"No se pudo cargar la vista SITFA para el PDF de la consulta vacía. Revisa que la sesión siga abierta y actualiza la extensión y SITFA Lite juntos. Los archivos anteriores se conservan.",
};
function status(message){byId("status").textContent=message;}
function failure(code){return Object.assign(new Error(code),{code});}
// Motivos técnicos de la evidencia PDF: vocabulario fijo, sin datos de causas.
const evidenceReasons=["estructura","sesion","cambio","pantalla","tiempo","pagina","acceso","permiso","pestaña","ventana","captura"];
function safeCode(error,fallback){return Object.hasOwn(messages,error?.code)?error.code:fallback;}
let puenteRust=false,keepAlivePort=null,liberarLock=null,pingTimer=null;
function iniciarKeepAlive() {
  detenerKeepAlive();
  try {
    keepAlivePort=chrome.runtime.connect({name:"flow-keepalive"});
    keepAlivePort.onDisconnect.addListener(()=>{keepAlivePort=null;});
  } catch (_) {}
  if (navigator.locks?.request) {
    navigator.locks.request("flow_lite_keepalive_"+tabId,()=>new Promise(resolve=>{liberarLock=resolve;})).catch(()=>{});
  }
  pingTimer=setInterval(()=>{
    if (!running) return;
    try {keepAlivePort?.postMessage({ping:true});} catch (_) {}
    if (puenteRust && endpoint && key) {
      fetch(endpoint+"/ping",{method:"GET",cache:"no-store",
        headers:{"X-Sitfa-Code":key,"X-Sitfa-Extension":chrome.runtime.id},
        signal:AbortSignal.timeout(5000)}).catch(()=>{});
    }
  },8000);
}
function detenerKeepAlive() {
  if (pingTimer!==null) {clearInterval(pingTimer);pingTimer=null;}
  if (liberarLock) {try {liberarLock();} catch (_) {} liberarLock=null;}
  if (keepAlivePort) {try {keepAlivePort.disconnect();} catch (_) {} keepAlivePort=null;}
}
async function protegerConexion(proteger) {
  try {const propia=await chrome.tabs.getCurrent();if(propia?.id)await chrome.tabs.update(propia.id,{autoDiscardable:!proteger});}
  catch (_) {}
}
async function bridge(path,body) {
  let response;
  try {
    response=await fetch(endpoint+path,{method:body===undefined?"GET":"POST",cache:"no-store",
      headers:{"X-Sitfa-Code":key,"X-Sitfa-Extension":chrome.runtime.id,
        ...(body===undefined?{}:{"Content-Type":"application/json"}),
        ...(puenteRust&&path==="/complete"&&body?.id?{"X-Sitfa-Task":body.id}:{})},
      ...(body===undefined?{}:{body:JSON.stringify(body)}),signal:AbortSignal.timeout(path==="/complete"?90000:70000)});
  } catch (error) {throw failure(error?.name==="TimeoutError"?"LOCAL_TIMEOUT":"LOCAL_UNREACHABLE");}
  let data;
  try {data=await response.json();} catch (_) {throw failure("LOCAL_PROTOCOL");}
  if (!response.ok) throw failure(["CONNECTION_CODE","EXTENSION_ORIGIN","EXTENSION_CHANGED","TASK_EXPIRED","PAYLOAD_TOO_LARGE","LOCAL_TIMEOUT"].includes(data?.error)?data.error:"LOCAL_PROTOCOL");
  return data;
}
async function nextTask() {
  const hasta=Date.now()+60000;
  for(let aviso=false;;) {
    try {
      const task=await bridge("/next");
      if(aviso)status("Conectado. Se recuperó el enlace con SITFA Lite. Mantén abierta esta pestaña.");
      return task;
    } catch (error) {
      if(!running||!["LOCAL_UNREACHABLE","LOCAL_TIMEOUT"].includes(error?.code)||Date.now()>=hasta)throw error;
      aviso=true;status("Se interrumpió el enlace con SITFA Lite. Reintentando…");
      await new Promise(resolve=>setTimeout(resolve,1000));
    }
  }
}
async function inject(command,payload={}) {
  let results;
  try {
    results=await chrome.scripting.executeScript({target:frameId===null||command==="catalog"?{tabId,allFrames:true}:{tabId,frameIds:[frameId]},
      world:"MAIN",func:sitfaTask,args:[command,payload]});
  } catch (_) {throw failure("SITE_ACCESS");}
  const candidates=results.filter(r=>r.result!==null&&r.result!==undefined);
  if (!candidates.length) throw failure(command==="catalog"?"FOLLOWUP_REQUIRED":"SITFA_TASK");
  if (candidates.length!==1) throw failure("MULTIPLE_FORMS");
  if(candidates[0].result?.__sitfaError) throw Object.assign(failure(Object.hasOwn(messages,candidates[0].result.__sitfaError)?candidates[0].result.__sitfaError:"SITFA_TASK"),
    evidenceReasons.includes(candidates[0].result.motivo)?{motivo:candidates[0].result.motivo}:{});
  frameId=candidates[0].frameId;return candidates[0].result;
}
const allowedCommands=["catalog","capabilities","lock","unlock","prepare","search","download","search_and_download","evidence_open","evidence_capture","evidence_close"];
async function execute(command,payload={}) {
  if(!allowedCommands.includes(command)) throw failure("SITFA_TASK");
  if(command==="lock") {
    const res=await inject(command,payload);
    try {await chrome.tabs.update(tabId,{autoDiscardable:false});} catch (_) {}
    return res;
  }
  if(command==="unlock") {
    return inject(command,payload);
  }
  if(command==="evidence_capture") {
    let changed=false,stage="pestaña";
    const activated=info=>{if(info.windowId===windowId&&info.tabId!==tabId)changed=true;};
    let windowId;
    try {
      const tab=await chrome.tabs.get(tabId);windowId=tab.windowId;
      if(new URL(tab.url).origin!=="https://familia.pjud.cl" || tab.discarded)throw new Error("pestaña");
      stage="ventana";
      const win=await chrome.windows.get(windowId);
      // Chrome no pinta una ventana tapada por otra (p. ej., SITFA Lite): se trae al frente para la captura.
      await chrome.windows.update(windowId,{...(win.state==="minimized"?{state:"normal"}:{}),focused:true});
      await chrome.tabs.update(tabId,{active:true});
      chrome.tabs.onActivated.addListener(activated);
      await inject("evidence_show",payload);
      // Dar tiempo al compositor, también cuando la pestaña estaba en segundo plano.
      await new Promise(resolve=>setTimeout(resolve,600));
      const active=await chrome.tabs.query({windowId,active:true});
      if(changed || active.length!==1 || active[0].id!==tabId)throw new Error("pestaña");
      stage="captura";
      let png;
      try {png=await chrome.tabs.captureVisibleTab(windowId,{format:"png"});}
      catch (error) {throw new Error(/activeTab|all_urls|permission/i.test(String(error?.message))?"permiso":"captura");}
      stage="pestaña";
      await inject("evidence_show",payload);
      if(changed || !(await chrome.tabs.get(tabId)).active || !png.startsWith("data:image/png;base64,"))throw new Error("pestaña");
      return {png:png.slice("data:image/png;base64,".length),digest:payload.digest};
    } catch (error) {
      const motivo=evidenceReasons.includes(error?.motivo)?error.motivo:evidenceReasons.includes(error?.message)?error.message:
        error?.code==="SITE_ACCESS"?"acceso":error?.code?"pagina":stage;
      throw Object.assign(failure("EVIDENCE_CAPTURE"),{motivo});
    }
    finally {chrome.tabs.onActivated.removeListener(activated);try {await inject("evidence_close");}catch(_) {}}
  }
  if(command!=="catalog" || !payload.screen) return inject(command,payload);
  if(!["seguimiento","litigantes","calendario_informes","calendario_medidas"].includes(payload.screen)) throw failure("SCREEN_OPEN");
  const current=await inject("catalog");
  if(current.pantalla===payload.screen) return current;
  status("Abriendo la pantalla de consulta elegida en SITFA…");
  await inject("navigate",{screen:payload.screen});frameId=null;
  const until=Date.now()+15000;
  while(Date.now()<until) {
    await new Promise(resolve=>setTimeout(resolve,250));
    try {
      const catalog=await inject("catalog");
      if(catalog.pantalla===payload.screen) {
        status("Conectado. Opciones de la pantalla elegida cargadas.");return catalog;
      }
    } catch (_) {}
  }
  throw failure("SCREEN_OPEN");
}
async function disconnect() {
  running=false;
  detenerKeepAlive();
  if (frameId!==null) {try {await execute("unlock");} catch (_) {}}
  try {await chrome.tabs.update(tabId,{autoDiscardable:true});} catch (_) {}
  await protegerConexion(false);
  key=null;endpoint=null;frameId=null;connecting=false;
  byId("connect").disabled=false;byId("disconnect").disabled=true;byId("code").disabled=false;
}
byId("connect").addEventListener("click",async()=>{
  if (running || busy || connecting) return;
  if (!Number.isInteger(tabId) || tabId<=0) {status("Abre esta conexión pulsando el icono de la extensión desde la pestaña SITFA.");return;}
  const match=/^(\d{1,5})-([0-9a-f]{32})$/.exec(byId("code").value.trim());
  if (!match || Number(match[1])<1 || Number(match[1])>65535) {status("Copia el código completo desde SITFA Lite.");return;}
  endpoint="http://127.0.0.1:"+match[1];key=match[2];frameId=null;
  connecting=true;byId("connect").disabled=true;byId("code").disabled=true;
  status("Comprobando el enlace con SITFA Lite…");
  try {
    // Validar el enlace local no depende de que Seguimiento ya esté abierto.
    const enlace=await bridge("/connect",{});puenteRust=Number.isInteger(enlace?.parallel);
    running=true;connecting=false;byId("code").value="";
    await protegerConexion(true);
    try {await chrome.tabs.update(tabId,{autoDiscardable:false});} catch (_) {}
    iniciarKeepAlive();
    byId("connect").disabled=true;byId("disconnect").disabled=false;
    status("Conectado. Vuelve a SITFA Lite y pulsa Cargar opciones. Mantén abierta esta pestaña.");
    while (running) {
      const task=await nextTask();
      if (!running) break;
      if (task.idle) continue;
      busy=true;byId("disconnect").disabled=true;
      let result;
      try {result={id:task.id,ok:true,result:await execute(task.command,task.payload)};}
      catch (error) {
        const code=safeCode(error,"SITFA_TASK");
        const motivo=evidenceReasons.includes(error?.motivo)?error.motivo:undefined;
        result={id:task.id,ok:false,error:code,...(motivo?{motivo}:{})};
        status(messages[code]+(motivo?" Motivo técnico: "+motivo+".":""));
      }
      // Python ya dejó de esperar esta tarea (plazo vencido): la respuesta tardía se descarta sin cortar la conexión.
      try {await bridge("/complete",result);} catch (error) {if (error?.code!=="TASK_EXPIRED") throw error;}
      busy=false;byId("disconnect").disabled=false;
    }
  } catch (error) {
    status(messages[safeCode(error,"LOCAL_PROTOCOL")]);
  } finally {busy=false;await disconnect();}
});
byId("disconnect").addEventListener("click",()=>{
  if (busy || connecting) return;
  // Cambia la bandera; /next finaliza su espera acotada antes de limpiar el contexto.
  running=false;status("Desconectado. Para volver a conectar, copia el código actual de SITFA Lite.");
});
