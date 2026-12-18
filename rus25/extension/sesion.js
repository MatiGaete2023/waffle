'use strict';
// Datos persistidos: huellas, filas y estados. El Excel y la evidencia visible viven solo en RAM.
const storeLocal=()=>chrome.storage.local;
const exclusiva=fn=>navigator.locks.request('waffle-rus25',{ifAvailable:true},lock=>{
  check(lock,'Otro panel está trabajando. Espera y actualiza el cruce.');return fn();
});
const ocupado=x=>x.apProtegida||String(x.o.TT??'')!=='';
const errorSesion='El avance cambió en otra ventana. Vuelve a cargar el mismo libro.';
class Sesion {
  static async abrir(file){
    const bytes=await file.arrayBuffer();
    const id=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes)),v=>v.toString(16).padStart(2,'0')).join('');
    const libro=await leerLibro(new File([bytes],file.name));
    const s=new Sesion();
    Object.assign(s,{id,libro,slot:'rus25:2:'+id,filas:new Map(),marcas:new Set(),grupos:new Map(),emergencia:false});
    const db=await storeLocal().get(null),old=db[s.slot];
    check(!old||old.version===2,'Versión de sesión incompatible.');
    s.token=old?.token||null;
    s.datos=old?.datos||{};
    const anteriores=new Map();
    for(const [indice,v] of Object.entries(db)){
      if(v?.origen===id&&v.estado==='comprobada'&&v.recibo&&v.n)anteriores.set(v.n,{...v,indice});
    }
    const counts=new Map();
    for(const x of libro.completas){
      const k=R25.clave(x.o);
      counts.set(k,(counts.get(k)||0)+1);
    }
    for(const x of libro.completas){
      const {n,o}=x,key=R25.clave(o),court=key.split('-')[0];
      const mod=Object.keys(R25.modalidades).find(k=>R25.modalidades[k]===R25.norm(o.MODALIDAD));
      const grupo=mod&&/^[1-9]\d*$/.test(court)?court+'|'+mod:'?';
      if(!s.grupos.has(grupo))s.grupos.set(grupo,{court,mod,label:grupo==='?'?'Sin clasificar':(o.TRIBUNAL?.trim()||court)+' · '+R25.modalidades[mod],ns:[]});
      s.grupos.get(grupo).ns.push(n);
      const texto=String(o.OBSERVACION??'').replace(/\r\n?/g,'\n');
      const kh=await hash('ingreso|'+key),th=await hash(texto);
      const a={kh,th,grupo,previa:ocupado(x),unica:counts.get(key)===1};
      s.filas.set(n,a);
      if(a.previa)continue;
      const m=s.datos[n],anterior=anteriores.get(n);
      if(m)check(m.kh===kh&&m.th===th,'El avance local no corresponde al contenido de la fila '+n);
      if(!a.unica)continue;
      let heredada=false;
      if(anterior?.huella===th&&anterior.recibo){
        let due='';
        try{due=R25.iso(o.FECHAVENCIMIENTO)}catch{}
        heredada=anterior.indice===kh||anterior.indice===await diario({key,due});
      }
      if((m?.estado==='confirmada'&&m.recibo)||heredada){
        s.marcas.add(n);
      }else if(db[kh]?.estado==='reservada'||m?.estado==='reservada'){
        s.datos[n]={kh,th,estado:'incierta'};
      }
    }
    return s;
  }
  estado(n){
    if(this.filas.get(n)?.previa)return 'previa';
    if(this.marcas.has(n))return 'confirmada';
    const m=this.datos[n];
    return m?.excluida?'excluida':m?.estado||'pendiente';
  }
  conteo(ns=this.filas.keys()){
    const c={total:0,previa:0,confirmada:0,pendiente:0,excluida:0,hoy:0,duplicado:0,incierta:0,error:0};
    for(const n of ns){c.total++;c[this.estado(n)]++}
    return c;
  }
  async vigente(){
    const actual=(await storeLocal().get(this.slot))[this.slot];
    check((actual?.token||null)===this.token,errorSesion);
  }
  async guardar(cambios,extra={}){
    check(!this.emergencia,'Descarga el avance de emergencia antes de continuar.');
    await this.vigente();
    const datos={...this.datos};
    for(const [n,cambio] of cambios){
      const {kh,th}=this.filas.get(n);
      datos[n]={kh,th,...datos[n],...cambio};
    }
    const token=crypto.randomUUID();
    await storeLocal().set({...extra,[this.slot]:{version:2,token,datos}});
    check((await storeLocal().get(this.slot))[this.slot]?.token===token,'No se pudo comprobar el avance guardado.');
    this.datos=datos;this.token=token;
  }
  async revisarReservas(rows){
    const db=await storeLocal().get(null),cambios=[];
    for(const r of rows){
      const {kh}=this.filas.get(r.n);
      const anterior=db[await diario(r)];
      if(anterior?.estado==='comprobada'&&anterior.origen===this.id&&anterior.n===r.n&&
        anterior.huella===this.filas.get(r.n).th&&anterior.recibo)this.marcas.add(r.n);
      if(!this.marcas.has(r.n)&&(db[kh]?.estado==='reservada'||anterior?.estado==='reservada')){
        cambios.push([r.n,{estado:'incierta',excluida:false}]);
      }
    }
    if(cambios.length)await this.guardar(cambios);
  }
  async reservar(r,day){
    const {kh,th,unica,previa}=this.filas.get(r.n),k=await diario(r);
    check(!previa&&unica&&['pendiente','hoy'].includes(this.estado(r.n))&&th===await hash(r.text)&&kh===await hash('ingreso|'+r.key),'La fila ya no es válida.');
    for(const key of [k,kh])check((await storeLocal().get(key))[key]?.estado!=='reservada','Intento sin resolver. Actualiza el cruce.');
    const marca={intento:crypto.randomUUID(),estado:'reservada',fecha:day,huella:th,origen:this.id,n:r.n};
    await this.guardar([[r.n,{estado:'incierta'}]],{[k]:marca,[kh]:marca});
    for(const key of [k,kh])check((await storeLocal().get(key))[key]?.intento===marca.intento,'Reserva incompleta. Revisa la bitácora.');
    return {marca,k,kh};
  }
  async confirmar(r,{marca,k,kh},id){
    this.marcas.add(r.n);
    try{
      const recibo=await hash(id),ok={...marca,estado:'comprobada',recibo};
      await this.guardar([[r.n,{estado:'confirmada',recibo}]],{[k]:ok,[kh]:ok});
    }catch(e){
      this.emergencia=true;
      throw Error('Alta comprobada sin respaldo local. Descarga ahora antes de cerrar. '+e.message);
    }
  }
}
