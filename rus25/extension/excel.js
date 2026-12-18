// Lector acotado a libros OOXML de Waffle. No ejecuta macros, fórmulas ni vínculos.
(() => {
'use strict';
const exigir=(ok,m)=>{if(!ok)throw Error(m)};
async function libro(file){
  exigir(/\.xlsx$/i.test(file.name)&&file.size<65*1024*1024,'Selecciona un .xlsx de menos de 65 MB.');
  const b=new Uint8Array(await file.arrayBuffer()),v=new DataView(b.buffer);
  const u=i=>v.getUint16(i,true),d=i=>v.getUint32(i,true);
  const utf=new TextDecoder('utf-8',{fatal:true}), entries=new Map();
  let end=b.length-22;
  while(end>=Math.max(0,b.length-65557)&&d(end)!==0x06054b50)end--;
  exigir(end>=0&&d(end)===0x06054b50&&u(end+10)<5000,'Libro dañado o cifrado.');
  const directory=d(end+16),index=new Map();
  let pos=directory,budget=90*1024*1024;
  for(let i=0;i<u(end+10);i++){
    exigir(d(pos)===0x02014b50&&!(u(pos+8)&1),'ZIP inválido o cifrado.');
    const name=utf.decode(b.slice(pos+46,pos+46+u(pos+28)));
    exigir(!entries.has(name)&&!/(vbaProject\.bin$|_xmlsignatures\/)/i.test(name),'ZIP ambiguo, firmado o con macros.');
    index.set(name,pos);
    entries.set(name,[d(pos+42),d(pos+20),d(pos+24),u(pos+10),d(pos+16)]);
    pos+=46+u(pos+28)+u(pos+30)+u(pos+32);
  }
  exigir(pos===end&&u(end+8)===entries.size&&d(end+12)===end-directory,'Directorio ZIP incompatible.');
  const lut=Uint32Array.from({length:256},(_,x)=>{
    for(let j=0;j<8;j++) x=x&1?0xedb88320^(x>>>1):x>>>1;
    return x>>>0;
  });
  let original='';
  async function xml(name){
    exigir(entries.has(name),'Falta una parte del libro.');
    const [off,n,un,method,crc]=entries.get(name);
    exigir(d(off)===0x04034b50&&[0,8].includes(method)&&(budget-=un)>=0,'Libro incompatible o demasiado grande.');
    const start=off+30+u(off+26)+u(off+28);
    let stream=new Blob([b.slice(start,start+n)]).stream();
    if(method===8)stream=stream.pipeThrough(new DecompressionStream('deflate-raw'));
    const rd=stream.getReader(),out=new Uint8Array(un);
    let j=0,c=-1;
    for(;;){
      const {done,value}=await rd.read(); if(done)break;
      exigir(j+value.length<=un,'Tamaño de ZIP incoherente.');
      out.set(value,j);j+=value.length;
      for(const x of value)c=lut[(c^x)&255]^(c>>>8);
    }
    exigir(j===un&&((~c)>>>0)===crc,'Integridad del Excel incorrecta.');
    const s=utf.decode(out);
    if(/^xl\/worksheets\//.test(name))original=s;
    exigir(!/<!DOCTYPE|<!ENTITY/i.test(s),'XML no permitido.');
    const root=new DOMParser().parseFromString(s,'application/xml');
    exigir(!root.querySelector('parsererror'),'XML inválido.');
    return root;
  }
  const all=(n,t)=>Array.from(n.getElementsByTagNameNS('*',t));
  const str=n=>all(n,'t').map(e=>e.textContent).join('');
  const w=await xml('xl/workbook.xml');
  exigir(!['1','true'].includes(all(w,'workbookPr')[0]?.getAttribute('date1904')),'Fechas 1904 incompatibles.');
  const sheets=all(w,'sheet').filter(s=>s.getAttribute('name').trim().toUpperCase()==='INFORMES');
  exigir(sheets.length===1&&[null,'visible'].includes(sheets[0].getAttribute('state')),'Falta la hoja visible INFORMES.');
  const id=sheets[0].getAttributeNS('http://schemas.openxmlformats.org/officeDocument/2006/relationships','id');
  const rel=all(await xml('xl/_rels/workbook.xml.rels'),'Relationship').filter(s=>s.getAttribute('Id')===id);
  exigir(id&&rel.length===1&&!rel[0].hasAttribute('TargetMode'),'Hoja ambigua o externa.');
  const path=rel[0].getAttribute('Target').replace(/^\/xl\//,'');
  exigir(/^worksheets\/sheet\d+\.xml$/.test(path),'Ruta de hoja incompatible.');
  const shared=entries.has('xl/sharedStrings.xml')?all(await xml('xl/sharedStrings.xml'),'si').map(str):[];
  const sheet=await xml('xl/'+path),data=all(sheet,'sheetData');
  exigir(data.length===1,'Datos ambiguos.');
  let keys,prev=0,rows=[],hidden=0;
  const completas=[];
  for(const row of all(data[0],'row')){
    const n=Number(row.getAttribute('r'));
    exigir(n>prev&&n<100000,'Numeración de filas incompatible.');prev=n;
    const oculta=['true','1'].includes(row.getAttribute('hidden'));
    if(oculta)hidden++;
    const cells=new Map(),refs=new Set();let formula=false,apProtegida=false,errorTexto=false;
    for(const el of all(row,'c')){
      const ref=/^([A-Z]+)(\d+)$/.exec(el.getAttribute('r'));
      exigir(ref&&+ref[2]===n&&!refs.has(ref[1]),'Referencias de celda incompatibles.');
      refs.add(ref[1]);
      const t=el.getAttribute('t'),val=all(el,'v')[0]?.textContent??'';
      if(all(el,'f').length||t==='e'){
        formula=true;
        if(ref[1]==='AP')apProtegida=true;
        if(t==='e'&&keys?.get(ref[1])==='OBSERVACION')errorTexto=true;
      }
      let s=t==='inlineStr'?str(el):t==='s'?shared[val]:val;
      exigir(s!==undefined,'Cadena inválida.');
      if(s!=='')cells.set(ref[1],s);
    }
    if(!cells.size&&!formula)continue;
    if(!keys){
      exigir(n===1&&!formula,'Se necesita la cabecera original en la fila 1.');
      keys=new Map();const unique=new Set();
      for(const [col,h] of cells){
        const key=R25.norm(h).replace(/[. _]+/g,'');
        exigir(!unique.has(key),'Hay encabezados repetidos.');keys.set(col,key);unique.add(key);
      }
      for(const h of ['OBSERVACION','SITFATRIBUNALCODIGO','SITFACAUSARUS','SITFAINGRESORUS'])
        exigir(unique.has(h),'Falta la columna '+h+'. Usa el Excel completo de Waffle.');
      exigir(keys.get('AP')==='TT','La cabecera AP1 debe ser TT. No se registró nada.');
      continue;
    }
    const o=Object.create(null);
    for(const [col,value] of cells)if(keys.has(col))o[keys.get(col)]=value;
    const item={n,o,apProtegida,errorTexto,oculta};
    completas.push(item);
    if(!oculta)rows.push(item);
  }
  exigir(keys&&completas.length,'No hay datos.');
  // Conserva el resto del libro, incluidas las demás hojas, metadatos y estilos.
  // Solo se sustituye la entrada ZIP de INFORMES. No hay recálculo de fórmulas.
  const sheetName='xl/'+path;
  function empaquetar(bytes,compressed){
    const [off]=entries.get(sheetName);
    const siguiente=Math.min(directory,...[...entries.values()].map(e=>e[0]).filter(n=>n>off));
    const central=index.get(sheetName);
    exigir(d(off)===0x04034b50&&utf.decode(b.slice(off+30,off+30+u(off+26)))===sheetName,'Hoja ZIP ambigua.');
    const head=b.slice(off,off+30+u(off+26)+u(off+28));
    const tail=b.slice(directory);
    const lh=new DataView(head.buffer),cd=new DataView(tail.buffer);
    const delta=head.length+compressed.length-(siguiente-off);
    let crc=-1;
    for(const val of bytes)crc=lut[(crc^val)&255]^(crc>>>8);
    for(const [view,start] of [[lh,0],[cd,central-directory+2]]){
      view.setUint16(start+6,u(central+8)&~14,true);
      view.setUint16(start+8,8,true);
      view.setUint32(start+14,~crc,true);
      view.setUint32(start+18,compressed.length,true);
      view.setUint32(start+22,bytes.length,true);
    }
    for(const p of index.values()){
      const offset=d(p+42);
      if(offset>off)cd.setUint32(p-directory+42,offset+delta,true);
    }
    cd.setUint32(end-directory+16,directory+delta,true);
    return [b.subarray(0,off),head,compressed,b.subarray(siguiente,directory),tail];
  }
  const base=file.name.replace(/\.xlsx$/i,'').replace(/_RUS25_\d{8}_\d{6}$/,'');
  async function copia(numeros){
    const objetivo=new Set(numeros),faltan=new Set(objetivo);
    const disponibles=new Map(completas.map(x=>[x.n,x]));
    for(const n of objetivo){
      const x=disponibles.get(n);
      exigir(x&&!x.apProtegida&&!x.o.TT,'AP'+n+' no está vacía o no se puede editar.');
    }
    const sello=new Date().toISOString().slice(0,19).replace(/[-:]/g,'').replace('T','_');
    const nombre=base+'_RUS25_'+sello+'.xlsx';
    let parts=[b];
    if(objetivo.size){
      // Aplicar solo a los elementos row y c originales. Mantener el atributo de estilo en AP.
      const xmlNuevo=original.replace(/<row\b[^>]*?(?:\/>|>[\s\S]*?<\/row>)/g,row=>{
        const n=Number(row.slice(0,row.indexOf('>')).match(/\sr="(\d+)"/)?.[1]);
        if(!faltan.has(n))return row;
        const refs=[...row.matchAll(/<c\b[^>]*?(?:\/>|>[\s\S]*?<\/c>)/g)];
        let at=row.indexOf('</row>'),len=0,style='';
        for(const c of refs){
          const ref=c[0].match(/\sr="([A-Z]+)(\d+)"/);
          exigir(ref&&+ref[2]===n,'Referencia de celda incompatible.');
          const col=ref[1];
          if(col==='AP'){
            at=c.index;len=c[0].length;style=c[0].match(/\ss="\d+"/)?.[0]||'';break;
          }
          if(col.length>2||(col.length===2&&col>'AP')){at=c.index;break}
          at=c.index+c[0].length;
        }
        exigir(at>0&&refs.length,'No se pudo localizar AP'+n);
        faltan.delete(n);
        return row.slice(0,at)+'<c r="AP'+n+'"'+style+'><v>1</v></c>'+row.slice(at+len);
      });
      exigir(!faltan.size,'No se pudieron ubicar todas las filas TT.');
      const bytes=new TextEncoder().encode(xmlNuevo);
      const compressed=new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(new CompressionStream('deflate-raw'))).arrayBuffer());
      parts=empaquetar(bytes,compressed);
    }
    const out=new File(parts,nombre,{type:'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'});
    if(objetivo.size){
      const check=await libro(out);
      exigir(check.completas.length===completas.length,'Cambió el número de filas de la copia.');
      for(const x of check.completas){
        const a=disponibles.get(x.n);
        exigir(a&&x.oculta===a.oculta&&x.o.TT===(objetivo.has(x.n)?'1':a.o.TT),'Falló la comprobación de AP'+x.n);
      }
    }
    return out;
  }
  return {rows,completas,hidden,copia};
}
globalThis.leerLibro=libro;
})();
