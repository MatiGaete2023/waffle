/* Esta funcion se ejecuta en el formulario. No usa document.cookie ni almacenes. */
async function sitfaTask(command, payload) {
  let diaryPhase='CONTEXTO';
  // Fase de las consultas de listado, para dar a cada falla su código.
  let faseXls=command==="download";
  let encryptedValues=[];
  // Léxico conservador: nunca reconocer una llamada dentro de texto, plantilla, comentario o regex.
  const realCode = text => text.replace(
    /\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$)|"(?:\\[\s\S]|[^"\\])*(?:"|$)|'(?:\\[\s\S]|[^'\\])*(?:'|$)|`(?:\\[\s\S]|[^`\\])*(?:`|$)|\/(?![/*])(?:\\[^\n]|\[(?:\\[^\n]|[^\]\\\n])*\]|[^/\\\n])+\/[a-z]*/g,
    value => ' '.repeat(value.length));
  const boundedBytes = async (response, limit) => {
    const reader=response.body?.getReader();
    if(!reader)throw new Error("HISTORY_RESPONSE");
    const received=[];let length=0;
    try {
      while(true) {
        const {done,value}=await reader.read();if(done)break;
        length+=value.byteLength;
        if(length>limit){await reader.cancel();throw new Error("HISTORY_RESPONSE");}
        received.push(value);
      }
    } finally {reader.releaseLock();}
    const bytes=new Uint8Array(length);let offset=0;
    for(const value of received){bytes.set(value,offset);offset+=value.length;}
    return bytes;
  };
  try {
  if (location.origin !== "https://familia.pjud.cl") return null;
  const form = document.querySelector('form[name="InformesPpalForm"],form[name="MaoPpalForm"]');
  if (!form) return null;
  const carga=form.name==="MaoPpalForm";
  const endpoint = "https://familia.pjud.cl/SITFAWEB/"+(carga?"MaoDAction.do":"InformesDAction.do");
  if (new URL(form.action,location.href).href!==endpoint || form.method.toLowerCase()!=="post") return null;
  const screen=carga&&form.querySelector('[name="COD_TribunalDist"]')?"carga":form.querySelector('[name="COD_Lengueta"]')&&document.getElementById("tablaEspera")?"seguimiento":
    form.querySelector('[name="COD_EstBusqueda"]')?"litigantes":
    form.querySelector('#ExcelInformesPorVencer1,[name="ExcelInformesPorVencer1"]')?"calendario_informes":
    form.querySelector('#ExcelMedidasPorVencer1,[name="ExcelMedidasPorVencer1"]')?"calendario_medidas":null;
  if (!screen) return null;
  // 2.9.0 es el contrato base de capacidades. La versión de distribución la agrega conexion.js desde el manifiesto.
  if(command==='capabilities') return {tipo:'CSMP_RUS_CAPACIDADES',version:'2.9.0',flow_rust_rapido:2,
    protocolos:{bitacoras_lectura:1,descarga_conjunta:1,pdf_seleccion:1,pdf_copia_fija:1,calendario_lectura:1,historia_lectura:1,historico_lectura:2,search_and_download:1},escritura_rus:false};
  const actions={seguimiento:"Buscar medida",litigantes:"Consulta Informe",calendario_informes:"Buscar Inf.",calendario_medidas:"Buscar",carga:"Aud.Carga Func.-"};
  const menus={seguimiento:"89",litigantes:"94",calendario_informes:"91",calendario_medidas:"90",carga:"29"};
  const fields={seguimiento:`COD_Centro GLS_TribunalOrigen FLG_Consulta COD_Lengueta
    COD_Tribunal_sel TIP_Consulta COD_CentroResidencial COD_PlazoIntervencion TIP_Informe
    COD_TiempoEspera TIP_Causa ROL_Causa ERA_Causa RUT_Consulta RUT_DvConsulta
    COD_TipLitigante CHK_Consulta FEC_Inicio FEC_Fin irAccion NUM_PaginaEspera
    NUM_TotalEspera NUM_PaginaCumplimiento NUM_TotalCumplimiento NUM_PaginaInforme
    NUM_TotalInforme NUM_PaginaEgreso NUM_TotalEgreso`,
    litigantes:`COD_Centro GLS_TribunalOrigen FLG_Consulta COD_Tribunal_sel TIP_Consulta TIP_Causa ROL_Causa ERA_Causa RUT_Consulta RUT_DvConsulta CHK_Consulta FEC_Inicio FEC_Fin irAccion COD_Medida COD_EstBusqueda NUM_PaginaInforme NUM_Total`,
    calendario_informes:`FLG_Busqueda COD_TribunalActual GLS_TribunalActual busquedaPorTribunal TIP_Consulta COD_Tribunal_sel FEC_Inicio COD_Mes_sel COD_Anio_Sel CHK_Contrae irAccion`,
    calendario_medidas:`FLG_Busqueda COD_TribunalActual GLS_TribunalActual busquedaPorTribunal TIP_Consulta COD_Tribunal_sel FEC_Inicio COD_Mes_sel COD_Anio_Sel CHK_Contrae irAccion`,
    carga:`GLS_Tribunal COD_Rus COD_TribunalDist FEC_Desde FEC_Hasta irAccion`};
  const allowed = new Set(fields[screen].split(/\s+/));
  const validPairs = pairs => Array.isArray(pairs) && pairs.length<=100 &&
    pairs.every(p=>Array.isArray(p)&&p.length===2&&allowed.has(p[0])&&typeof p[1]==="string") &&
    new Set(pairs.map(([k])=>k)).size===pairs.length && new Map(pairs).get("irAccion")===actions[screen];
  const evidenceBytes = doc => {
    const copy=doc.documentElement.cloneNode(true);
    const live=doc.querySelectorAll("input,select,textarea"),clones=copy.querySelectorAll("input,select,textarea");
    live.forEach((e,i)=>{
      const c=clones[i];if(e.tagName==="SELECT")Array.from(e.options).forEach((o,j)=>c.options[j].toggleAttribute("selected",o.selected));
      else if(e.tagName==="TEXTAREA")c.textContent=e.value;
      else {c.setAttribute("value",e.value);if(["checkbox","radio"].includes(e.type))c.toggleAttribute("checked",e.checked);}
    });
    return new TextEncoder().encode(copy.outerHTML);
  };
  const sha256 = async data => Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256",data))).map(x=>x.toString(16).padStart(2,"0")).join("");
  const restoreEvidenceSelection = (doc,win,pairs,labels) => {
    const evidenceForm=doc.querySelector('form[name="InformesPpalForm"],form[name="MaoPpalForm"]');
    if(!evidenceForm)throw new Error("estructura");
    const submitted=new Map(pairs);
    const localTabMap={Espera:"tdEspera", Cumplimiento:"tdCumplimiento", Informes:"tdInforme", Egresados:"tdEgreso"};
    const defaultSelectText=name=>labels[name]||`Seleccionado (${submitted.get(name)||""})`;
    const controls=name=>Array.from(evidenceForm.elements).filter(e=>e.name===name);
    const ensureSelectOption=(e,name,value)=>{
      if(Array.from(e.options).some(o=>o.value===value))return;
      const option=doc.createElement("option");
      option.value=value;
      option.textContent=defaultSelectText(name);
      option.setAttribute("data-sitfa-restored","1");
      e.append(option);
    };
    const ensureDateEnabled=name=>{for(const e of controls(name)){e.disabled=false;e.readOnly=false;}};
    const apply=(name,value,notify=false)=>{
      // La paginación pertenece a la respuesta del servidor, no al aspecto del PDF.
      if(/^NUM_(Pagina|Total)/.test(name))return false;
      const list=controls(name);if(!list.length)return false;
      let applied=false;
      for(const e of list) {
        if(e.type==="radio"||e.type==="checkbox") {
          e.checked=e.value===value;applied=applied||e.checked;
          if(e.checked)e.setAttribute("checked","checked"); else e.removeAttribute("checked");
          continue;
        }
        if(e.tagName==="SELECT") {
          ensureSelectOption(e,name,value);
          e.value=value;applied=true;
          Array.from(e.options).forEach(o=>o.toggleAttribute("selected",o.value===value));
          if(notify)e.dispatchEvent(new win.Event("change",{bubbles:true}));
          continue;
        }
        e.disabled=false;
        e.value=value;
        e.setAttribute("value",value);
        applied=true;
      }
      return applied;
    };
    const activateTab=tab=>{
      if(!tab||!Object.values(localTabMap).includes(tab))return;
      try {
        if(typeof win.Lengueta==="function")win.Lengueta(tab);
        else doc.getElementById(tab)?.click();
      } catch(_) {}
      apply("COD_Lengueta",tab,false);
      // Refuerza el estado visual de pestañas en la evidencia.
      for(const id of Object.values(localTabMap)) {
        const item=doc.getElementById(id);if(!item)continue;
        item.setAttribute("data-sitfa-tab",id===tab?"active":"inactive");
        if(id===tab){item.style.outline="2px solid #1b4f9c";item.style.outlineOffset="-2px";}
      }
    };
    // La respuesta "sin registros" de SITFA puede volver a los valores por defecto.
    // La evidencia se corrige solo dentro del iframe usado para el PDF; la página
    // original del usuario no se modifica.
    if(screen==="seguimiento")activateTab(submitted.get("COD_Lengueta"));
    // Orden importante: tribunal/modalidad pueden reconstruir otros selectores.
    for(const name of ["COD_Tribunal_sel","COD_TribunalDist"])if(submitted.has(name))apply(name,submitted.get(name),true);
    if(submitted.has("TIP_Consulta"))apply("TIP_Consulta",submitted.get("TIP_Consulta"),true);
    if(submitted.has("TIP_Informe"))apply("TIP_Informe",submitted.get("TIP_Informe"),true);
    for(const [name,value] of pairs)if(!["COD_Tribunal_sel","COD_TribunalDist","TIP_Consulta","TIP_Informe"].includes(name))apply(name,value,false);
    if(screen==="seguimiento"||screen==="litigantes") {
      const checked=submitted.get("FLG_Consulta")==="1"||submitted.has("CHK_Consulta");
      const check=controls("CHK_Consulta")[0];if(check){check.checked=checked; if(checked)check.setAttribute("checked","checked"); else check.removeAttribute("checked");}
      try {if(typeof win.Seleccion==="function")win.Seleccion();} catch(_) {}
      ensureDateEnabled("FEC_Inicio");ensureDateEnabled("FEC_Fin");
      // Seleccion() puede reponer las fechas de hoy; prevalece la consulta enviada.
      for(const name of ["FEC_Inicio","FEC_Fin","FLG_Consulta"])if(submitted.has(name))apply(name,submitted.get(name),false);
      if(check){check.checked=checked; if(checked)check.setAttribute("checked","checked"); else check.removeAttribute("checked");}
      if(submitted.has("COD_Lengueta"))activateTab(submitted.get("COD_Lengueta"));
    } else if(screen.startsWith("calendario_")) {
      try {if(typeof win.cambiacheck==="function")win.cambiacheck();} catch(_) {}
      for(const [name,value] of pairs)apply(name,value,false);
      ensureDateEnabled("FEC_Inicio");
      ensureDateEnabled("FEC_Fin");
    }
    // Marca el formulario de evidencia reconstruido y fuerza un último repaso.
    evidenceForm.setAttribute("data-sitfa-evidence-restored","1");
    for(const [name,value] of pairs)apply(name,value,false);
  };
  const evidenceClose = () => {
    const run=window.__sitfaRun;
    if(run?.evidence) {
      run.evidence.remove();
      for(const item of run.evidenceScroll||[])try{item.window.scrollTo(item.x,item.y);}catch(_){}
      delete run.evidence;delete run.evidenceFrame;delete run.evidenceDigest;delete run.evidenceShownDigest;delete run.evidenceDocument;delete run.evidenceScroll;delete run.evidenceContext;
    }
    const cover=document.getElementById("sitfaDescargaLocal");if(cover)cover.style.visibility="visible";
  };
  if(command==="evidence_close") {evidenceClose();return {ok:true};}
  if(command==="evidence_open") {
    if(!window.__sitfaRun || !validPairs(payload.pairs) || !Array.isArray(payload.context) || !payload.context.length ||
       payload.context.length>12 || payload.context.some(row=>!Array.isArray(row)||row.length!==2||row.some(v=>typeof v!=="string"||v.length>500))) throw new Error("estructura");
    const labels={};
    for(const [name,value] of payload.pairs) {
      const select=Array.from(form.elements).find(e=>e.name===name&&e.tagName==="SELECT");
      const option=Array.from(select?.options||[]).find(o=>o.value===value);
      if(option)labels[name]=option.textContent.trim();
    }
    evidenceClose();
    const panel=document.createElement("div");panel.id="sitfaEvidenciaLocal";
    panel.style.cssText="position:fixed;inset:0;z-index:2147483646;background:white;display:flex;flex-direction:column";
    const frame=document.createElement("iframe");frame.name="sitfaEvidenciaConsulta";
    frame.style.cssText="width:100%;flex:1;min-height:0;border:0;background:white";
    panel.append(frame);document.body.append(panel);
    const blocker=document.createElement("div");blocker.style.cssText="position:absolute;inset:0;z-index:1";panel.append(blocker);
    window.__sitfaRun.evidence=panel;window.__sitfaRun.evidenceFrame=frame;
    try {
      await new Promise((resolve,reject)=>{
        const timer=setTimeout(()=>reject(new Error("tiempo")),60000);
        frame.addEventListener("load",()=>{
          try {
            if(frame.contentWindow.location.href==="about:blank")return;
            if(frame.contentWindow.location.href!==endpoint)throw new Error("sesion");
            clearTimeout(timer);resolve();
          } catch(error) {clearTimeout(timer);reject(error);}
        });
        // POST de consulta nativo: Chrome conserva la autenticación y renderiza SITFA.
        const request=document.createElement("form");request.method="post";request.action=endpoint;request.target=frame.name;
        request.style.display="none";
        for(const [name,value] of payload.pairs) {
          const e=document.createElement("input");e.type="hidden";e.name=name;e.value=value;request.append(e);
        }
        document.body.append(request);
        try {HTMLFormElement.prototype.submit.call(request);} finally {request.remove();}
      });
      // Refleja los valores actuales de los controles sin modificar la página.
      const doc=frame.contentDocument;
      restoreEvidenceSelection(doc,frame.contentWindow,payload.pairs,labels);
      // El contexto solicitado queda en los píxeles y en el DOM verificado,
      // incluso si SITFA omite los selectores de una respuesta vacía.
      const context=doc.createElement("div");context.id="sitfaContextoConsulta";
      context.setAttribute("data-context",JSON.stringify(payload.context));
      context.style.cssText="display:block!important;visibility:visible!important;opacity:1!important;position:sticky!important;top:0!important;z-index:2147483647!important;background:#e8f1ff!important;color:#16395b!important;font:15px Arial!important;padding:12px!important;border:2px solid #1b4f9c!important;white-space:normal!important";
      context.textContent="Consulta solicitada · "+payload.context.map(([label,value])=>label+": "+value).join(" · ");
      doc.body.prepend(context);
      frame.contentWindow.scrollTo(0,0);
      const data=evidenceBytes(doc),digest=await sha256(data);
      if(data.length>80*1024*1024)throw new Error("estructura");
      // SITFA sigue ejecutando AJAX tras cargar y altera su DOM. La captura muestra una copia sin scripts
      // de exactamente lo verificado (sandbox sin allow-scripts ni allow-forms); la vista viva se cierra.
      const still=document.createElement("iframe");still.name="sitfaEvidenciaFija";
      still.setAttribute("sandbox","allow-same-origin");still.style.cssText=frame.style.cssText;
      const doctype=doc.doctype?new XMLSerializer().serializeToString(doc.doctype):"";
      await new Promise((resolve,reject)=>{
        const timer=setTimeout(()=>reject(new Error("tiempo")),10000);
        still.addEventListener("load",()=>{clearTimeout(timer);resolve();},{once:true});
        still.srcdoc=doctype+new TextDecoder().decode(data);
        panel.insertBefore(still,frame);
      });
      frame.remove();
      const shown=still.contentDocument;
      for(const e of shown.querySelectorAll('noscript,meta[http-equiv="refresh" i]'))e.remove();
      const shownContext=shown.getElementById("sitfaContextoConsulta");
      if(!shownContext)throw new Error("estructura");
      window.__sitfaRun.evidenceFrame=still;
      window.__sitfaRun.evidenceDigest=digest;
      window.__sitfaRun.evidenceShownDigest=await sha256(evidenceBytes(shown));
      window.__sitfaRun.evidenceDocument=shown;
      window.__sitfaRun.evidenceContext=shownContext;
      const chunks=[];for(let i=0;i<data.length;i+=32768)chunks.push(String.fromCharCode(...data.subarray(i,i+32768)));
      return {status:200,type:"text/html; charset=utf-8",body:btoa(chunks.join("")),digest};
    } catch(error) {evidenceClose();throw error;}
  }
  // Chrome solo captura lo visible: la copia fija se reduce hasta caber entera en la ventana. Sin esto el PDF
  // cortaba el final de la página (en los calendarios, la última semana: días 29, 30 y 31).
  const fitEvidence = run => {
    const frame=run.evidenceFrame,panel=run.evidence,doc=frame.contentDocument;
    panel.style.overflow="hidden";
    Object.assign(frame.style,{transform:"",transformOrigin:"0 0",flex:"1",width:"100%",height:""});
    const viewW=panel.clientWidth,viewH=panel.clientHeight;
    const fullW=Math.max(viewW,doc.documentElement.scrollWidth,doc.body?.scrollWidth||0);
    const fullH=Math.max(viewH,doc.documentElement.scrollHeight,doc.body?.scrollHeight||0);
    const scale=Math.max(0.25,Math.min(1,viewW/fullW,viewH/fullH));
    if(scale<1)Object.assign(frame.style,{flex:"none",width:viewW/scale+"px",height:viewH/scale+"px",transform:`scale(${scale})`});
  };
  if(command==="evidence_show") {
    const run=window.__sitfaRun;
    if(!run?.evidenceFrame || payload.digest!==run.evidenceDigest || !/^[a-f0-9]{64}$/.test(payload.digest))throw new Error("estructura");
    const doc=run.evidenceFrame.contentDocument;
    if(run.evidenceFrame.contentWindow.location.href!=="about:srcdoc" || doc.querySelector('input[type="password"]'))throw new Error("sesion");
    // La copia fija no ejecuta scripts: cualquier cambio entre la verificación y la captura la invalida.
    if(run.evidenceDocument!==doc || await sha256(evidenceBytes(doc))!==run.evidenceShownDigest)throw new Error("cambio");
    if(!run.evidenceScroll) {
      run.evidenceScroll=[];
      let w=window;
      while(w!==w.top) {
        const element=w.frameElement;if(!element)break;
        const parent=w.parent;run.evidenceScroll.push({window:parent,x:parent.scrollX,y:parent.scrollY});
        element.scrollIntoView({block:"start",inline:"start",behavior:"instant"});w=parent;
      }
    }
    fitEvidence(run);
    if(run.evidenceFrame.clientWidth<400 || run.evidenceFrame.clientHeight<200)throw new Error("pantalla");
    run.evidenceFrame.contentWindow.scrollTo(0,0);
    const context=run.evidenceContext,style=context&&run.evidenceFrame.contentWindow.getComputedStyle(context);
    const rect=context?.getBoundingClientRect();
    if(!context?.isConnected || style.display==="none" || style.visibility!=="visible" || Number(style.opacity)!==1 ||
       rect.top<0 || rect.bottom>run.evidenceFrame.clientHeight || rect.width<300 || rect.height<20)throw new Error("pantalla");
    // Sin cuadros pintados (pestaña oculta o ventana tapada) se informa en vez de esperar sin límite.
    await new Promise((resolve,reject)=>{
      const timer=setTimeout(()=>reject(new Error("pantalla")),5000);
      requestAnimationFrame(()=>requestAnimationFrame(()=>{clearTimeout(timer);resolve();}));
    });
    const cover=document.getElementById("sitfaDescargaLocal");if(cover)cover.style.visibility="hidden";
    return {ok:true};
  }
  if (command==="navigate") {
    if (!Object.hasOwn(menus,payload.screen) || window.__sitfaRun) throw new Error("estructura");
    const target="https://familia.pjud.cl/SITFAWEB/"+(payload.screen==="carga"?"MAOViewAccion.do?TipMenuMAO=":"InformesViewAccion.do?TipMenuINF=")+menus[payload.screen];
    setTimeout(()=>location.assign(target),100);return {navigating:true};
  }
  const field = name => form.querySelector('[name="'+name+'"]');
  const tabMap = {Espera:"tdEspera", Cumplimiento:"tdCumplimiento", Informes:"tdInforme", Egresados:"tdEgreso"};
  const activeTab = () => typeof idLengueta === "string" ? idLengueta : field("COD_Lengueta")?.value||"";
  const changeTab = id => {
    if (!document.getElementById(id)) throw new Error("estructura");
    if (activeTab() !== id) {
      if (typeof Lengueta === "function") Lengueta(id);
      else document.getElementById(id).click();
    }
  };
  const options = name => Object.fromEntries(Array.from(field(name)?.options || [])
    .filter(o => /^[1-9]\d{0,7}$/.test(o.value) || (name==="COD_Tribunal_sel" && screen.startsWith("calendario_") && o.value==="-1"))
    .map(o=>[o.value,o.textContent.trim().slice(0,160)]));
  const select = (name,value) => {
    const e=field(name);
    if (!e) throw new Error("estructura");
    if (e.tagName === "SELECT" && !Array.from(e.options).some(o=>o.value === value))
      throw new Error("opcion");
    if (e.value !== value) {e.value=value;e.dispatchEvent(new Event("change",{bubbles:true}));}
  };
  const snapshot = () => Array.from(form.elements).filter(e=>e.name && allowed.has(e.name))
    .map(e=>({name:e.name,value:e.value,checked:e.checked,disabled:e.disabled,type:e.type}));
  const restoreField = item => {
    const e=item.type==="radio"?Array.from(form.elements).find(e=>e.name===item.name&&e.type==="radio"&&e.value===item.value):field(item.name);if (!e) return;
    if (e.tagName === "SELECT" && !Array.from(e.options).some(o=>o.value===item.value))
      throw new Error("filtro");
    e.value=item.value;if (["checkbox","radio"].includes(e.type)) e.checked=item.checked;
    return e;
  };
  if (command === "catalog") {
    if(screen==="carga") return {pantalla:screen,tribunales:options("COD_TribunalDist"),modalidades:{},informes:{},medidas:{},pestanas:[],estados:{},meses:{},anios:{},
      capacidades:{consulta:true,firmas_cobertura_completa:false},seleccion:{desde:field("FEC_Desde")?.value,hasta:field("FEC_Hasta")?.value}};
    if (screen!=="seguimiento") {
      let tribunales=options("COD_Tribunal_sel");
      // La opción global no se mezcla con tribunales individuales en un lote.
      if (Object.keys(tribunales).some(k=>k!=="-1")) delete tribunales["-1"];
      return {pantalla:screen,tribunales,modalidades:{},informes:{},medidas:{},pestanas:[],
        estados:options("COD_EstBusqueda"),meses:options("COD_Mes_sel"),anios:options("COD_Anio_Sel"),
        seleccion:{estado:field("COD_EstBusqueda")?.value,mes:field("COD_Mes_sel")?.value,anio:field("COD_Anio_Sel")?.value}};
    }
    const before=activeTab(), reportBefore=field("TIP_Informe")?.value;
    let reports,measures;
    try {changeTab("tdCumplimiento");measures=options("TIP_Informe");changeTab("tdInforme");reports=options("TIP_Informe");}
    finally {
      if (before) changeTab(before);
      if (field("TIP_Informe") && Array.from(field("TIP_Informe").options).some(o=>o.value===reportBefore))
        field("TIP_Informe").value=reportBefore;
    }
    return {pantalla:screen,tribunales:options("COD_Tribunal_sel"), modalidades:options("TIP_Consulta"), informes:reports,medidas:measures,
      pestanas:Object.keys(tabMap).filter(k=>document.getElementById(tabMap[k])),
      seleccion:{tribunal:field("COD_Tribunal_sel")?.value||"", modalidad:field("TIP_Consulta")?.value||"",
        pestaña:before,informe:reportBefore,desde:field("FEC_Inicio")?.value,hasta:field("FEC_Fin")?.value}};
  }
  if (command === "lock") {
    if (window.__sitfaRun) throw new Error("SITFA_BUSY");
    const ambito=typeof payload.flow_scope==="string"&&/^[0-9a-f]{32}$/.test(payload.flow_scope)?payload.flow_scope:null;
    if(ambito&&payload.flow_cache==="record")window.__sitfaReuse={ambito,paginas:new Map(),bytes:0};
    else if(!ambito||payload.flow_cache!=="replay"||window.__sitfaReuse?.ambito!==ambito)delete window.__sitfaReuse;
    window.__sitfaRun={fields:snapshot(),tab:activeTab(),ambito,cache:payload.flow_cache};
    const cover=document.createElement("div");cover.id="sitfaDescargaLocal";
    cover.textContent="Descargando el lote. Usa Cancelar en la herramienta para detenerlo.";
    cover.style.cssText="position:fixed;inset:0;z-index:2147483647;background:#f3f6fa;padding:48px;font:22px sans-serif;color:#20324d";
    document.body.appendChild(cover);
    window.__sitfaRun.blockKey=e=>{e.preventDefault();e.stopImmediatePropagation();};
    window.addEventListener("keydown",window.__sitfaRun.blockKey,true);
    return {ok:true};
  }
  if (command === "unlock") {
    evidenceClose();
    const original=window.__sitfaRun;
    let restored=true;
    try {
      if (original) {
        try {if (screen==="seguimiento" && original.tab) changeTab(original.tab);} catch (_) {restored=false;}
        for (const item of original.fields) {
          try {const e=restoreField(item);if(e)e.disabled=item.disabled;else restored=false;}
          catch (_) {restored=false;}
        }
      }
    } finally {
      document.getElementById("sitfaDescargaLocal")?.remove();
      if (original) window.removeEventListener("keydown",original.blockKey,true);
      delete window.__sitfaRun;
      // Solo la transición explícita primera -> segunda fase del mismo paquete conserva el ámbito.
      if(!(original?.cache==="record"&&payload.flow_cache==="record"&&original.ambito===payload.flow_scope&&window.__sitfaReuse?.ambito===payload.flow_scope))delete window.__sitfaReuse;
    }
    return {ok:true,restored};
  }
  if (!window.__sitfaRun) throw new Error("SITFA_BUSY");
  if (command === "prepare") {
    const s=payload.selection;
    if ((s.screen||"seguimiento")!==screen || (!/^[1-9]\d*$/.test(s.tribunal) && !(screen.startsWith("calendario_")&&s.tribunal==="-1")))
      throw new Error("opcion");
    if(screen==="carga") {
      select("COD_TribunalDist",s.tribunal);
      const day=value=>{
        if(typeof value!=="string"||!/^\d{2}\/\d{2}\/\d{4}$/.test(value))throw new Error("filtro");
        const [d,m,y]=value.split("/").map(Number),date=new Date(Date.UTC(y,m-1,d));
        if(date.getUTCFullYear()!==y||date.getUTCMonth()!==m-1||date.getUTCDate()!==d)throw new Error("filtro");return date;
      };
      const difference=(day(s.end)-day(s.start))/86400000;
      if(difference<0||difference>30)throw new Error("filtro");
      const desde=field("FEC_Desde"),hasta=field("FEC_Hasta");
      if(!desde||!hasta)throw new Error("estructura");
      desde.value=s.start;hasta.value=s.end;
      const button=form.querySelector('input[type="submit"][name="irAccion"][value="Aud.Carga Func.-"]');
      if(!button)throw new Error("estructura");
      const pairs=Array.from(new FormData(form,button).entries());
      if(!pairs.some(([k])=>k==="irAccion"))pairs.push(["irAccion",actions[screen]]);
      if(!validPairs(pairs))throw new Error("estructura");
      return {pairs};
    }
    select("COD_Tribunal_sel",s.tribunal);
    if(screen==="seguimiento") {
      if (!tabMap[s.tab] || !["1","2","3","4"].includes(s.modality)) throw new Error("opcion");
      changeTab(tabMap[s.tab]);select("TIP_Consulta",s.modality);
    } else if(screen==="litigantes") select("COD_EstBusqueda",s.state);
    else {
      select("COD_Mes_sel",s.month);select("COD_Anio_Sel",s.year);
      const radios=Array.from(form.elements).filter(e=>e.name==="TIP_Consulta"&&e.type==="radio");
      if (!radios.some(e=>e.value==="1")) throw new Error("estructura");
      for (const e of radios) e.checked=e.value==="1";
    }
    if (screen==="seguimiento" && s.tab === "Informes") select("TIP_Informe",s.report);
    else if (s.tab === "Cumplimiento" && field("TIP_Informe")) {
      select("TIP_Informe",s.report || "0");
    }
    // Primero todas las selecciones basicas; sus manejadores pueden reiniciar filtros.
    const filters=new Set(["COD_CentroResidencial","COD_PlazoIntervencion","COD_TiempoEspera","TIP_Causa",
      "ROL_Causa","ERA_Causa","RUT_Consulta","RUT_DvConsulta","COD_TipLitigante","COD_Medida"]);
    if (payload.keep_filters && !screen.startsWith("calendario_")) {
      for (const item of window.__sitfaRun.fields) if (filters.has(item.name)) restoreField(item);
    } else if (!screen.startsWith("calendario_")) {
      for (const name of filters) {
        const e=field(name);if (!e) continue;
        if (e.tagName === "SELECT") {
          const reset=Array.from(e.options).find(o=>["-1","0",""].includes(o.value));
          if (!reset) throw new Error("filtro");e.value=reset.value;
        } else e.value=["RUT_Consulta","RUT_DvConsulta","ROL_Causa"].includes(name) ? "" : "0";
      }
    }
    const check=field("CHK_Consulta"),from=field("FEC_Inicio"),to=field("FEC_Fin");
    if (!screen.startsWith("calendario_")) {
      if (!check || !from || !to || !field("FLG_Consulta")) throw new Error("estructura");
      check.checked=Boolean(payload.dates);
      if (typeof Seleccion === "function") Seleccion();
      if (payload.dates) {from.disabled=false;to.disabled=false;from.value=payload.dates.start;to.value=payload.dates.end;}
    }
    for (const e of form.elements) if (/^NUM_(Pagina|Total)/.test(e.name)) e.value="";
    const oldAlert=window.alert;let rejected=false;
    try {
      window.alert=()=>{rejected=true;};
      if(screen.startsWith("calendario_")) {
        if(typeof cambiacheck!=="function") throw new Error("estructura");
        cambiacheck();
      } else {
        if(typeof Envio!=="function") throw new Error("estructura");
        if(Envio()===false) rejected=true;
      }
      if(rejected) throw new Error("filtro");
    }
    finally {window.alert=oldAlert;}
    if (screen==="seguimiento") {const f=field("COD_Lengueta");if(!f)throw new Error("estructura");f.value=tabMap[s.tab];}
    if (screen==="litigantes") {const f=field("TIP_Consulta");if(!f)throw new Error("estructura");f.value="2";}
    if (!screen.startsWith("calendario_")) {const f=field("FLG_Consulta");if(!f)throw new Error("estructura");f.value=payload.dates ? "1" : "0";}
    const button=form.querySelector('input[type="submit"][name="irAccion"][value="'+actions[screen]+'"]');
    if (!button || new URL(form.action,location.href).href!==endpoint || form.method.toLowerCase()!=="post")
      throw new Error("estructura");
    const pairs=Array.from(new FormData(form,button).entries());
    if (!pairs.some(([k])=>k==="irAccion")) pairs.push(["irAccion",actions[screen]]);
    if (pairs.some(([k,v])=>!allowed.has(k) || typeof v!=="string") ||
        new Set(pairs.map(([k])=>k)).size!==pairs.length) throw new Error("estructura");
    return {pairs};
  }
  let url,init;
  let diaryParams=null,calendarArgs=null,startedAt=new Date().toISOString();
  // Argumentos literales de una llamada JS en onclick/href: números o textos entre comillas (con comas internas).
  const literalCalls=(text,name)=>{
    const out=[];const re=new RegExp("\\b"+name+"\\s*\\(","g");let m;
    while((m=re.exec(text))) {
      const args=[];let i=m.index+m[0].length,ok=false;
      while(i<text.length) {
        while(text[i]===" ")i++;
        const q=text[i];let value="";
        if(q==="'"||q==='"') {
          i++;
          while(i<text.length&&text[i]!==q){if(text[i]==="\\"&&i+1<text.length)i++;value+=text[i++];}
          if(text[i]!==q)break;i++;
        } else {
          const d=/^\d{1,20}/.exec(text.slice(i));if(!d)break;value=d[0];i+=value.length;
        }
        args.push(value);
        while(text[i]===" ")i++;
        if(text[i]===","){i++;continue;}
        if(text[i]===")"){ok=true;}
        break;
      }
      if(ok)out.push(args);
    }
    return out;
  };
  // Igual que window.open en la página ISO-8859-1: «Ó» viaja como %D3; nunca otra codificación.
  const latin1=value=>Array.from(value).map(c=>{
    const code=c.charCodeAt(0);
    if(/[A-Za-z0-9\-_.~\/:]/.test(c))return c;
    if(code>255)throw new Error("estructura");
    return "%"+code.toString(16).toUpperCase().padStart(2,"0");
  }).join("");
  // Índice de la página validada por cada consulta; se descarta antes del siguiente search/unlock.
  const indexarPagina=(doc,pairs)=>{
    const observaciones=new Map(),historias=new Map(),personas=new Map(),calendarios=new Map();
    const sumar=(map,key)=>map.set(key,(map.get(key)||0)+1);
    const selected=new Map(pairs);
    const tableIds={tdEspera:"tablaEspera",tdCumplimiento:"tablaCumplimiento",tdInforme:"tablaInforme",tdEgreso:"tablaEgresados"};
    const table=doc.getElementById(tableIds[selected.get("COD_Lengueta")]);
    if(!table)return {observaciones,historias,personas,calendarios};
    const limpio=valor=>valor.replace(/[.-]/g, "").toUpperCase().replace(/^0+/, "");
    const completo=/^(?:[0-9]{1,9}|[0-9]{1,3}(?:\.[0-9]{3}){1,2})-[0-9kK]$/;
    for(const el of table.querySelectorAll("[onclick],[href]"))for(const attr of ["onclick","href"]) {
      const raw=el.getAttribute(attr)||"";
      for(const match of raw.matchAll(/\bShowObservaciones\s*\(([^()]*)\)/g)) {
        const args=match[1].split(",").map(s=>{
          const m=/^(?:(\d{1,20})|'(\d{1,20})'|"(\d{1,20})")$/.exec(s.trim());return m?(m[1]||m[2]||m[3]):null;
        });
        if(args.length===6&&args.every(v=>v!==null))sumar(observaciones,JSON.stringify(args));
      }
      for(const call of literalCalls(raw,"ShowInformesProgramados")) {
        if(call.length===12)sumar(calendarios,JSON.stringify(call));
      }
      const text=raw.replace(/^javascript:/i,''),code=realCode(text);
      for(const match of code.matchAll(/(?<![\w$.])ShowHistoria\s*\(/g)) {
        const tail=text.slice(match.index+match[0].length);
        const end=tail.indexOf(')');if(end<0)continue;
        const a=tail.slice(0,end).split(",").map(s=>{const x=/^(?:(\d{1,20})|'([^'\\]*)'|"([^"\\]*)")$/.exec(s.trim());return x?(x[1]??x[2]??x[3]):null;});
        if(a.length===3&&a.every(v=>v!==null))sumar(historias,JSON.stringify(a));
      }
      for(const match of code.matchAll(/(?<![\w$.])ShowHistoriaRut\s*\(/g)) {
        const tail=text.slice(match.index+match[0].length);
        const end=tail.indexOf(')');if(end<0)continue;
        const literal=/^(?:([0-9]{1,10})|'([0-9.kK-]{1,14})'|"([0-9.kK-]{1,14})")$/.exec(tail.slice(0,end).trim());
        if(!literal)continue;
        const argumento=literal[1]??literal[2]??literal[3];
        if(completo.test(argumento)){sumar(personas,limpio(argumento));continue;}
        if(!/^(?:[0-9]{1,10}|[0-9]{1,3}(?:\.[0-9]{3}){1,2}|[0-9]{1,9}[kK])$/.test(argumento))continue;
        const fila=el.closest("tr");
        if(!fila||fila.closest("table")!==table)continue;
        const ruts=new Set([...fila.cells].map(c=>c.textContent.trim()).filter(v=>completo.test(v)).map(limpio));
        if(ruts.size===1){const pedido=ruts.values().next().value;if([pedido,pedido.slice(0,-1)].includes(limpio(argumento)))sumar(personas,pedido);}
      }
    }
    return {observaciones,historias,personas,calendarios};
  };
  const asignarPagina=(bytes,pairs)=>{
    let html;
    try {html=new TextDecoder("utf-8",{fatal:true}).decode(bytes);}
    catch (_) {html=new TextDecoder("windows-1252").decode(bytes);}
    const doc=new DOMParser().parseFromString(html,"text/html");
    window.__sitfaRun.diaryDocument=doc;
    window.__sitfaRun.diaryPairs=pairs;
    window.__sitfaRun.diaryIndex=indexarPagina(doc,pairs);
  };
  if(command==="calendar_open") {
    const run=window.__sitfaRun,args=payload.args;
    if(screen!=="seguimiento" || !run?.diaryDocument || !Array.isArray(args) || args.length!==12 ||
       args.some(v=>typeof v!=="string"||v.length>300))throw new Error("CALENDAR_CONTEXT");
    diaryPhase='IDENTIDAD';
    const selected=new Map(run.diaryPairs);
    if(args[2]!==selected.get("COD_Tribunal_sel") || [0,1,2,3,10].some(i=>!/^\d{1,20}$/.test(args[i])))throw new Error("estructura");
    const tableIds={tdEspera:"tablaEspera",tdCumplimiento:"tablaCumplimiento",tdInforme:"tablaInforme",tdEgreso:"tablaEgresados"};
    const table=run.diaryDocument.getElementById(tableIds[selected.get("COD_Lengueta")]);
    if(!table)throw new Error("estructura");
    const matches=run.diaryIndex?.calendarios.get(JSON.stringify(args))||0;
    if(matches!==1)throw new Error("CALENDAR_LINK");
    const tip=selected.get("TIP_Consulta");
    if(!/^[1-4]$/.test(tip||""))throw new Error("estructura");
    // Mismo orden que ShowInformesProgramados de la página (TIP_Programa = TIP_Consulta del formulario).
    const pairs=[["tipo_popUp","8"],["ID_Ingreso",args[10]],["TIP_Programa",tip],["CRR_IdCausa",args[0]],["CRR_IdParte",args[1]],
      ["COD_Tribunal",args[2]],["COD_Centro",args[3]],["TIP_Consulta",tip],["GLS_Rit",args[4]],["FEC_IngEfectivo",args[5]],
      ["GLS_Centro",args[6]],["GLS_Nombre",args[7]],["REM_Informe",args[9]],["PLZ_Intervencion",args[8]],["ID_Ingreso",args[10]],
      ["FLG_MejorNinez",args[11]]];
    calendarArgs=args;
    url="https://familia.pjud.cl/SITFAWEB/IrPopUpInformesAccion.do?"+pairs.map(([k,v])=>k+"="+latin1(v)).join("&");
    init={method:"GET"};
  } else
  if(command==="diary_open") {
    const run=window.__sitfaRun,expected=payload.params;
    if(screen!=="seguimiento" || !run?.diaryDocument || !expected || typeof expected!=="object")throw new Error("DIARY_CONTEXT");
    diaryPhase='IDENTIDAD';
    const names=["tipo_popUp","CRR_IdCausa","COD_Tribunal","TIP_Consulta","ID_Ingreso","COD_Etapa","FLG_MejorNinez"];
    if(Object.keys(expected).length!==names.length || names.some(k=>typeof expected[k]!=="string"||!/^\d{1,20}$/.test(expected[k])) ||
       !["11","12","13"].includes(expected.tipo_popUp) || !["1","2","3","4"].includes(expected.TIP_Consulta))throw new Error("estructura");
    const selected=new Map(run.diaryPairs);
    if(expected.COD_Tribunal!==selected.get("COD_Tribunal_sel")||expected.TIP_Consulta!==selected.get("TIP_Consulta"))throw new Error("estructura");
    const tableIds={tdEspera:"tablaEspera",tdCumplimiento:"tablaCumplimiento",tdInforme:"tablaInforme",tdEgreso:"tablaEgresados"};
    const table=run.diaryDocument.getElementById(tableIds[selected.get("COD_Lengueta")]);
    if(!table)throw new Error("estructura");
    const tuple=[expected.CRR_IdCausa,expected.COD_Tribunal,expected.ID_Ingreso,expected.tipo_popUp,expected.COD_Etapa,expected.FLG_MejorNinez];
    const matches=run.diaryIndex?.observaciones.get(JSON.stringify(tuple))||0;
    if(matches!==1)throw new Error("DIARY_LINK");
    diaryParams=expected;
    url="https://familia.pjud.cl/SITFAWEB/IrPopUpInformesAccion.do?"+new URLSearchParams(names.map(k=>[k,expected[k]]));
    init={method:"GET"};
  } else if(command==="history_open") {
    const run=window.__sitfaRun,p=payload.params;
    if(screen!=="seguimiento"||!run?.diaryDocument||!p||typeof p!=="object")throw new Error("HISTORY_CONTEXT");
    diaryPhase='IDENTIDAD';
    if(Object.keys(p).length!==3||!["tribunal","rit","causa"].every(k=>typeof p[k]==="string")||
       !/^\d{1,4}$/.test(p.tribunal)||!/^[A-Za-z]{1,3}-\d{1,7}-\d{4}$/.test(p.rit)||!/^\d{1,20}$/.test(p.causa))
      throw new Error("HISTORY_IDENTITY");
    const selected=new Map(run.diaryPairs);
    if(p.tribunal!==selected.get("COD_Tribunal_sel"))throw new Error("HISTORY_IDENTITY");
    const tableIds={tdEspera:"tablaEspera",tdCumplimiento:"tablaCumplimiento",tdInforme:"tablaInforme",tdEgreso:"tablaEgresados"};
    const table=run.diaryDocument.getElementById(tableIds[selected.get("COD_Lengueta")]);
    if(!table)throw new Error("HISTORY_CONTEXT");
    const found=run.diaryIndex?.historias.get(JSON.stringify([p.tribunal,p.rit,p.causa]))||0;
    if(!found)throw new Error("HISTORY_LINK");
    const [tip,rol,era]=p.rit.split("-");
    const base="https://familia.pjud.cl/SITFAWEB/";
    diaryPhase='RED';
    const enc=await fetch(base+"Encrypt_AjaxAccion.do?opcion=1&TIP_Causa="+tip+"&ROL_Causa="+rol+"&ERA_Causa="+era+
      "&crr_idcausaUrl="+p.causa+"&cod_tribunalUrl="+p.tribunal,
      {method:"POST",credentials:"include",cache:"no-store",redirect:"error",
       headers:{"X-Requested-With":"XMLHttpRequest"},signal:AbortSignal.timeout(60000)});
    diaryPhase='RESPUESTA';
    const encText=new TextDecoder("utf-8",{fatal:true}).decode(await boundedBytes(enc,4096));
    if(enc.status!==200||encText.length>4096)throw new Error("HISTORY_RESPONSE");
    let data;try{data=JSON.parse(encText);}catch(_){throw new Error("HISTORY_RESPONSE");}
    const keys=["crr_causa","tip_causa","rol_causa","era_causa","cod_tribunal"];
    if(!data||typeof data!=="object"||Array.isArray(data)||Object.keys(data).length!==keys.length||
       keys.some(k=>typeof data[k]!=="string"||!/^[A-Za-z0-9%+/=._-]{1,512}$/.test(data[k])))throw new Error("HISTORY_RESPONSE");
    encryptedValues=keys.map(k=>data[k]);
    url=base+"ConsultaDetalleAtPublicoAccion.do?TipoPopup=3&a1="+data.crr_causa+"&b2="+data.tip_causa+"&c3="+data.rol_causa+
      "&d4="+data.era_causa+"&e5="+data.cod_tribunal+"&B4=1&FLG_Encripta=1";
    const u=new URL(url);
    if(u.origin!=="https://familia.pjud.cl"||u.pathname!=="/SITFAWEB/ConsultaDetalleAtPublicoAccion.do"||u.hash||
       [...u.searchParams.keys()].join()!=="TipoPopup,a1,b2,c3,d4,e5,B4,FLG_Encripta")throw new Error("HISTORY_RESPONSE");
    init={method:"GET"};
    diaryParams=p;
  } else if(command==="historico_open") {
    // P3c (D-H1, 19-nov-2026): Ingreso Histórico Protección («Historial Menores») de la persona de una fila VERIFICADA del
    // listado vigente. Solo con el RUT que la propia fila ofrece en su enlace ShowHistoriaRut; nunca un RUT arbitrario.
    const run=window.__sitfaRun,p=payload.params;
    if(screen!=="seguimiento"||!run?.diaryDocument||!p||typeof p!=="object")throw new Error("HISTORICO_CONTEXT");
    diaryPhase='IDENTIDAD';
    if(Object.keys(p).length!==2||typeof p.tribunal!=="string"||typeof p.rut!=="string"||
       !/^\d{1,4}$/.test(p.tribunal)||!/^\d{6,9}[0-9K]$/.test(p.rut))throw new Error("HISTORICO_IDENTITY");
    const selected=new Map(run.diaryPairs);
    if(p.tribunal!==selected.get("COD_Tribunal_sel"))throw new Error("HISTORICO_IDENTITY");
    const tableIds={tdEspera:"tablaEspera",tdCumplimiento:"tablaCumplimiento",tdInforme:"tablaInforme",tdEgreso:"tablaEgresados"};
    const table=run.diaryDocument.getElementById(tableIds[selected.get("COD_Lengueta")]);
    if(!table)throw new Error("HISTORICO_CONTEXT");
    const limpio = valor => valor.replace(/[.-]/g, "").toUpperCase().replace(/^0+/, "");
    const pedido = limpio(p.rut);
    const found=run.diaryIndex?.personas.get(pedido)||0;
    if(!found)throw new Error("HISTORICO_LINK");
    const cuerpo=pedido.slice(0,-1),dv=pedido.slice(-1);
    url="https://familia.pjud.cl/SITFAWEB/jsp/Tramitacion/PopUp/PopUpHistorial.jsp?tipo_popUp=77&RUT_Litigante="+cuerpo+"&RUT_DV="+dv;
    init={method:"GET"};
    diaryParams=p;
  } else
  if (command === "search") {
    const pairs=payload.pairs;
    if (!validPairs(pairs))
      throw new Error("estructura");
    url=endpoint;init={method:"POST",body:new URLSearchParams(pairs)};
    delete window.__sitfaRun.diaryDocument;delete window.__sitfaRun.diaryPairs;delete window.__sitfaRun.diaryIndex;
    const run=window.__sitfaRun, cache=window.__sitfaReuse;
    if(screen==="seguimiento"&&run.cache==="replay"&&payload.flow_cache==="replay"&&run.ambito===payload.flow_scope&&cache?.ambito===run.ambito){
      const previo=cache.paginas.get(JSON.stringify(pairs));
      if(previo){
        const bin=atob(previo.body),bytes=Uint8Array.from(bin,c=>c.charCodeAt(0));
        if(payload.index_dom!==false)asignarPagina(bytes,pairs);
        return previo;
      }
    }
  } else if (command === "search_and_download") {
    const pairs=payload.pairs;
    if (!validPairs(pairs))
      throw new Error("estructura");
    delete window.__sitfaRun.diaryDocument;delete window.__sitfaRun.diaryPairs;delete window.__sitfaRun.diaryIndex;
    const timeoutMs=Math.min(payload.timeout||60000,60000);
    const toBase64=buf=>{const c=[];for(let i=0;i<buf.length;i+=32768)c.push(String.fromCharCode(...buf.subarray(i,i+32768)));return btoa(c.join(""));};
    const response=await fetch(endpoint,{method:"POST",body:new URLSearchParams(pairs),credentials:"include",cache:"no-store",redirect:"error",
      signal:AbortSignal.timeout(timeoutMs)});
    const bytes=await boundedBytes(response,80*1024*1024);
    if(response.status!==200||!bytes.length)throw new Error("SITFA_HTTP");
    const htmlType=response.headers.get("content-type")||"";
    if(!htmlType.toLowerCase().includes("html"))throw new Error("estructura");
    if(screen==="seguimiento"&&payload.index_dom!==false)asignarPagina(bytes,pairs);
    const htmlObj={status:response.status,type:htmlType,body:toBase64(bytes)};
    if(screen==="seguimiento"){
      const run=window.__sitfaRun,cache=window.__sitfaReuse;
      if(run?.cache==="record"&&payload.flow_cache==="record"&&run.ambito===payload.flow_scope&&cache?.ambito===run.ambito){
        const llave=JSON.stringify(pairs),n=htmlObj.body.length;
        if(!cache.paginas.has(llave)&&cache.paginas.size<128&&n<=2*1024*1024&&cache.bytes+n<=24*1024*1024){cache.paginas.set(llave,htmlObj);cache.bytes+=n;}
      }
    }
    let htmlText;
    try{htmlText=new TextDecoder("utf-8",{fatal:true}).decode(bytes);}
    catch(_){htmlText=new TextDecoder("windows-1252").decode(bytes);}
    const showMatch=/function\s+ShowExcel\s*\(\s*\)\s*\{/.exec(htmlText);
    let rawUrl=null;
    if(showMatch){
      const after=htmlText.slice(showMatch.index+showMatch[0].length);
      const nextFn=/\bfunction\s+\w+\s*\(/.exec(after);
      const block=nextFn?after.slice(0,nextFn.index):after;
      const openMatch=/window\.open\s*\(\s*["']([^"']+)["']/.exec(block);
      if(openMatch)rawUrl=openMatch[1];
    }
    if(!rawUrl)return {html:htmlObj,excel:null};
    let u;
    try{u=new URL(rawUrl);}catch(_){throw new Error("estructura");}
    if(u.origin!=="https://familia.pjud.cl"||u.search||u.hash||!/^\/sitfa\/reportes\/[A-Za-z0-9_-]+\.xls$/.test(u.pathname))
      throw new Error("estructura");
    if(typeof payload.template==="string"&&payload.template.length>0){
      const sufijo="_"+payload.template+".xls";
      if(!u.pathname.endsWith(sufijo)||u.pathname.length<=("/sitfa/reportes/"+sufijo).length)
        throw new Error("estructura");
    }
    faseXls=true;
    const xlsResp=await fetch(u.href,{method:"GET",credentials:"include",cache:"no-store",redirect:"error",
      signal:AbortSignal.timeout(timeoutMs)});
    const xlsBytes=await boundedBytes(xlsResp,80*1024*1024);
    if(xlsResp.status!==200||!xlsBytes.length)throw new Error("XLS_HTTP");
    return {
      html:htmlObj,
      excel:{status:xlsResp.status,type:xlsResp.headers.get("content-type")||"",url:u.href,body:toBase64(xlsBytes)}
    };
  } else if (command === "download") {
    const u=new URL(payload.url);
    if (u.origin!=="https://familia.pjud.cl" || u.search || u.hash || !/^\/sitfa\/reportes\/[A-Za-z0-9_-]+\.xls$/.test(u.pathname))
      throw new Error("estructura");
    url=u.href;init={method:"GET"};
  } else throw new Error("estructura");
  diaryPhase='RED';
  const response=await fetch(url,{...init,credentials:"include",cache:"no-store",redirect:"error",
    signal:AbortSignal.timeout(Math.min(payload.timeout||60000,60000))});
  diaryPhase='RESPUESTA';
  const maxBytes=["history_open","historico_open"].includes(command)?8*1024*1024:80*1024*1024;
  if(command==="history_open"&&!/^text\/html(?:\s*;|$)/i.test(response.headers.get("content-type")||""))
    throw new Error("HISTORY_RESPONSE");
  if(command==="historico_open"&&!/^text\/html(?:\s*;|$)/i.test(response.headers.get("content-type")||""))
    throw new Error("HISTORICO_RESPONSE");
  let bytes=await boundedBytes(response,maxBytes);
  if(response.status!==200||!bytes.length)
    throw new Error(command==="search"?"SITFA_HTTP":command==="download"?"XLS_HTTP":"sesion");
  if(command==="historico_open") {
    // PopUpHistorial.jsp es un envoltorio con UN marco interno a IrPopUpPublicoAccion.do (estructura anónima del usuario,
    // 19-nov-2026): se sigue solo ese marco, del mismo sitio y esa ruta exacta; la tabla viene en su contenido.
    let shell;
    try{shell=new TextDecoder("utf-8",{fatal:true}).decode(bytes);}catch(_){shell=new TextDecoder("windows-1252").decode(bytes);}
    const envoltorio = document.createElement("template");
    envoltorio.innerHTML = shell;
    const frames = envoltorio.content.querySelectorAll("iframe,frame");
    if (frames.length !== 1 || frames[0].localName !== "iframe") throw new Error("HISTORICO_RESPONSE");
    let inner;
    try {inner = new URL(frames[0].getAttribute("src") || "", url);}
    catch (_) {throw new Error("HISTORICO_RESPONSE");}
    if (inner.origin !== "https://familia.pjud.cl" || inner.pathname !== "/SITFAWEB/IrPopUpPublicoAccion.do"
        || inner.hash || inner.username || inner.password) throw new Error("HISTORICO_RESPONSE");
    diaryPhase = 'RED';
    const second = await fetch(inner.href, {method:"GET",credentials:"include",cache:"no-store",redirect:"error",
      signal:AbortSignal.timeout(Math.min(payload.timeout || 60000, 60000))});
    diaryPhase = 'RESPUESTA';
    if (!/^text\/html(?:\s*;|$)/i.test(second.headers.get("content-type") || "")) throw new Error("HISTORICO_RESPONSE");
    bytes = await boundedBytes(second, maxBytes);
    if (second.status !== 200 || !bytes.length) throw new Error("HISTORICO_RESPONSE");
  }
  if(command==="history_open") {
    let html;
    try{html=new TextDecoder("utf-8",{fatal:true}).decode(bytes);}
    catch(_){html=new TextDecoder("windows-1252").decode(bytes);}
    // No devolver valores cifrados reflejados, ni sus variantes URL/HTML, a Python.
    const decoded=html.replace(/&#(?:x([0-9a-f]+)|(\d+));?/gi,(_,hex,dec)=>String.fromCodePoint(parseInt(hex||dec,hex?16:10)))
      .replace(/&amp;/gi,'&').replace(/&quot;/gi,'"').replace(/&apos;/gi,"'");
    const views=[html,decoded];
    for(const token of encryptedValues) {
      const variants=new Set([token]);
      try{variants.add(encodeURIComponent(token));}catch(_){}
      try{const dec=decodeURIComponent(token);variants.add(dec);variants.add(encodeURIComponent(dec));}catch(_){}
      if(views.some(view=>[...variants].some(value=>value&&view.includes(value))))throw new Error("HISTORY_REFLECTED");
    }
  }
  const chunks=[];
  for (let i=0;i<bytes.length;i+=32768) chunks.push(String.fromCharCode(...bytes.subarray(i,i+32768)));
  if(command==="search" && screen==="seguimiento") {
    const type=response.headers.get("content-type")||"";
    if(!type.toLowerCase().includes("html"))throw new Error("estructura");
    if(payload.index_dom!==false)asignarPagina(bytes,payload.pairs);
  }
  const resultado={status:response.status,type:response.headers.get("content-type")||"",body:btoa(chunks.join("")),
    ...(diaryParams?{params:diaryParams,startedAt,digest:await sha256(bytes)}:{}),
    ...(calendarArgs?{args:calendarArgs,startedAt,digest:await sha256(bytes)}:{})};
  if(command==="search"&&screen==="seguimiento"){
    const run=window.__sitfaRun,cache=window.__sitfaReuse;
    if(run?.cache==="record"&&payload.flow_cache==="record"&&run.ambito===payload.flow_scope&&cache?.ambito===run.ambito){
      const llave=JSON.stringify(payload.pairs),n=resultado.body.length;
      // Cupo total y por entrada. Ante cualquier diferencia se vuelve a consultar, nunca se supone equivalencia.
      if(!cache.paginas.has(llave)&&cache.paginas.size<128&&n<=2*1024*1024&&cache.bytes+n<=24*1024*1024){cache.paginas.set(llave,resultado);cache.bytes+=n;}
    }
  }
  return resultado;
  } catch (error) {
    if(command==='diary_open') {
      const explicit=['DIARY_CONTEXT','DIARY_LINK'].includes(error?.message)?error.message:null;
      const code=explicit || (diaryPhase==='RED'?(error?.name==='TimeoutError'?'DIARY_TIMEOUT':'DIARY_NETWORK'):
        diaryPhase==='IDENTIDAD'?'DIARY_IDENTITY':'DIARY_RESPONSE');
      return {__sitfaError:code};
    }
    if(command==='calendar_open') {
      const explicit=['CALENDAR_CONTEXT','CALENDAR_LINK'].includes(error?.message)?error.message:null;
      return {__sitfaError:explicit || (diaryPhase==='RED'?(error?.name==='TimeoutError'?'CALENDAR_TIMEOUT':'CALENDAR_NETWORK'):
        diaryPhase==='IDENTIDAD'?'CALENDAR_IDENTITY':'CALENDAR_RESPONSE')};
    }
    if(command==='history_open') {
      const explicit=['HISTORY_CONTEXT','HISTORY_LINK','HISTORY_IDENTITY','HISTORY_RESPONSE','HISTORY_REFLECTED'].includes(error?.message)?error.message:null;
      return {__sitfaError: explicit || (diaryPhase==='RED'?(error?.name==='TimeoutError'?'HISTORY_TIMEOUT':'HISTORY_NETWORK'):
        diaryPhase==='IDENTIDAD'?'HISTORY_IDENTITY':'HISTORY_RESPONSE')};
    }
    if(command==='historico_open') {
      const explicit=['HISTORICO_CONTEXT','HISTORICO_LINK','HISTORICO_IDENTITY','HISTORICO_RESPONSE'].includes(error?.message)?error.message:null;
      return {__sitfaError: explicit || (diaryPhase==='RED'?(error?.name==='TimeoutError'?'HISTORICO_TIMEOUT':'HISTORICO_NETWORK'):
        diaryPhase==='IDENTIDAD'?'HISTORICO_IDENTITY':'HISTORICO_RESPONSE')};
    }
    if(command==="evidence_open"||command==="evidence_show") {
      const motivo=["estructura","sesion","cambio","pantalla","tiempo"].includes(error?.message)?error.message:"pagina";
      return {__sitfaError:command==="evidence_open"?"EVIDENCE_OPEN":"EVIDENCE_CAPTURE",motivo};
    }
    // Consultas de listado: código cerrado según la causa; nunca el texto del error ni datos de la página.
    if(["lock","prepare","search","search_and_download","download"].includes(command)) {
      const motivo=error?.message;
      if(["SITFA_HTTP","XLS_HTTP","SITFA_BUSY","SITFA_STRUCTURE","SITFA_TIMEOUT"].includes(motivo))return {__sitfaError:motivo};
      if(error?.name==="TimeoutError")return {__sitfaError:"SITFA_TIMEOUT"};
      // `boundedBytes` rechaza un cuerpo sin lector o que excede el límite.
      if(motivo==="estructura"||motivo==="HISTORY_RESPONSE")return {__sitfaError:"SITFA_STRUCTURE"};
      // Red cortada o redirección (sesión vencida).
      if(error?.name==="TypeError"&&command!=="lock"&&command!=="prepare")return {__sitfaError:faseXls?"XLS_HTTP":"SITFA_HTTP"};
    }
    return {__sitfaError:"SITFA_TASK"};
  }
}
