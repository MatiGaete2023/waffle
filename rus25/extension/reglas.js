(() => {
'use strict';
const check=(ok,msg)=>{if(!ok)throw Error(msg)};
const norm=x=>String(x??'').trim().normalize('NFD').replace(/\p{M}/gu,'').toUpperCase().replace(/\s+/g,' ');
const prog=x=>norm(x).replace(/\s*[-–]\s*/g,'-');
const rut=x=>norm(x).replace(/[.\s-]/g,'').replace(/^0+/,'');
const today=()=>new Intl.DateTimeFormat('sv-SE',{timeZone:'America/Santiago',dateStyle:'short'}).format(new Date());
const months='enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre'.split(' ');
const modalidades=Object.freeze({'1':'RES','2':'AMB','3':'FAE','4':'DCE'});
function iso(x){
  x=String(x??'').trim();
  if(/^\d{5}(?:\.0+)?$/.test(x))return new Date((+x-25569)*86400000).toISOString().slice(0,10);
  const m=/^(\d{1,2})[/-](\d{1,2})[/-](\d{4})$/.exec(x);
  if(m)x=m[3]+'-'+m[2].padStart(2,'0')+'-'+m[1].padStart(2,'0');
  check(/^\d{4}-\d\d-\d\d$/.test(x)&&Number.isFinite(Date.parse(x))&&new Date(x).toISOString().startsWith(x),'Fecha inválida');
  return x;
}
function larga(x){const [y,m,d]=x.split('-');return +d+' de '+months[m-1]+' de '+y}
// El listado de SITFA determina la vista y el plazo. El Excel aporta clave, texto y TT.
function clave(o){
  return [o.SITFATRIBUNALCODIGO,o.SITFACAUSARUS,o.SITFAINGRESORUS]
    .map(v=>String(v??'').trim().replace(/\.0+$/,'').replace(/^0+(?=\d)/,'')).join('-');
}
function validar(r){
  check([r.court,r.cause,r.entry].every(x=>/^[1-9]\d{0,18}$/.test(x))&&r.key===[r.court,r.cause,r.entry].join('-'),'Clave SITFA inválida');
  check(Object.hasOwn(modalidades,r.mod),'Modalidad de SITFA desconocida');
  check(r.text?.trim(),'Falta el texto de OBSERVACION');
  check(r.text.length<=2000,'La observación supera los 2000 caracteres de SITFA');
}
function cruzar(data,completas){
  const porId=new Map(),repeticiones=new Map();
  for(const x of completas){
    const k=clave(x.o);
    if(!porId.has(k))porId.set(k,[]);
    porId.get(k).push(x);
  }
  for(const d of data)repeticiones.set(d.key,1+(repeticiones.get(d.key)||0));
  return data.map((d,i)=>{
    const xs=porId.get(d.key)||[];
    const x=xs.length===1?xs[0]:null;
    const [court,cause,entry]=d.key.split('-');
    const r=Object.freeze({...d,court,cause,entry,n:x?.n??'—',oculta:x?.oculta,
      indice:i,text:String(x?.o.OBSERVACION??'').replace(/\r\n?/g,'\n')});
    if(!xs.length)return {r,tipo:'ausente',motivo:'Sin coincidencia en Excel'};
    if(!x)return {r,tipo:'error',motivo:'Clave repetida en Excel · filas '+xs.map(a=>a.n).join(', ')};
    if(x.apProtegida||String(x.o.TT??'')!=='')return {r,tipo:'tt',motivo:/^1(?:\.0+)?$/.test(String(x.o.TT).trim())?'TT = 1':'AP no vacía'};
    if(repeticiones.get(d.key)>1)return {r,tipo:'error',motivo:'Ingreso repetido en SITFA'};
    try{
      check(!x.errorTexto,'OBSERVACION contiene un error de Excel');
      validar(r);
      return {r,tipo:'pendiente'};
    }catch(e){return {r,tipo:'error',motivo:e.message}}
  });
}
async function hash(text){
 const b=await crypto.subtle.digest('SHA-256',new TextEncoder().encode(text));
 return Array.from(new Uint8Array(b),v=>v.toString(16).padStart(2,'0')).join('');
}
globalThis.R25={norm,prog,rut,iso,today,larga,check,validar,clave,cruzar,hash,modalidades};
})();
