// Solo consultas. El botón de alta no pertenece a este módulo.
(()=>{
'use strict';
const {check,norm}=R25;
const inicio='/SITFAWEB/InformesViewAccion.do',post='/SITFAWEB/InformesDAction.do';
const ver=x=>x?.getClientRects().length&&getComputedStyle(x).visibility==='visible';
function consulta(){
  if(location.origin!=='https://familia.pjud.cl'||![inicio,post].includes(location.pathname)||document.getElementById('TablaInforme'))return null;
  const forms=[...document.forms].filter(f=>f.name==='InformesPpalForm'&&f.method==='post'&&f.action===location.origin+post);
  if(forms.length!==1||!ver(forms[0].querySelector('[name=TIP_Informe]')))return null;
  return forms[0];
}
function filtros(f){
  const activos=[];
  for(const [k,label] of Object.entries({RUT_Consulta:'RUT',ROL_Causa:'Rol',FEC_Inicio:'Desde',FEC_Fin:'Hasta',COD_CentroResidencial:'Programa',TIP_Causa:'Tipo de causa',ERA_Causa:'Año',COD_TipLitigante:'Litigante'})){
    const x=f.elements.namedItem(k);
    // SITFA precarga el año. Sin Rol ni Tipo de causa no limita la consulta.
    if(k==='ERA_Causa'&&['','0'].includes(f.elements.namedItem('ROL_Causa')?.value.trim()||'')&&
        ['','0','-1'].includes(f.elements.namedItem('TIP_Causa')?.value||''))continue;
    if(x&&!x.disabled&&ver(x)&&!['','0','-1'].includes(x.value.trim()))activos.push(label);
  }
  return activos;
}
async function buscar({court,mod}){
  const f=consulta();
  check(f&&['','tdInforme'].includes(f.elements.namedItem('COD_Lengueta')?.value)&&ver(f.querySelector('#tablaInforme')),
    'Abre la pestaña Informes o selecciona la vista manualmente.');
  check(!f.target&&!filtros(f).length,'Hay filtros activos. Revísalos en SITFA antes de cambiar de vista.');
  const select=k=>{
    const x=f.elements.namedItem(k);
    check(x?.tagName==='SELECT'&&!x.disabled&&!x.multiple,'Selector no disponible · '+k);
    return x;
  };
  const t=select('COD_Tribunal_sel'),m=select('TIP_Consulta'),p=select('COD_CentroResidencial'),tipo=select('TIP_Informe');
  const opcion=(x,v)=>[...x.options].filter(o=>o.value===v&&!o.disabled&&!o.closest('optgroup[disabled]'));
  check(/^[1-9]\d*$/.test(court)&&opcion(t,court).length===1,'El tribunal no está disponible en esta sesión.');
  check(Object.hasOwn(R25.modalidades,mod)&&opcion(m,mod).length===1,'Modalidad no disponible.');
  check(opcion(tipo,'1').length===1&&norm(opcion(tipo,'1')[0].textContent)==='POR VENCER (A 25 DIAS)','Filtro de informe desconocido.');
  const buttons=[...f.elements].filter(x=>x.type==='submit'&&x.name==='irAccion'&&norm(x.value)==='BUSCAR MEDIDA'&&ver(x));
  const btn=buttons[0];
  check(buttons.length===1&&!btn.disabled&&!btn.formTarget&&!btn.hasAttribute('formaction')&&!btn.hasAttribute('formmethod'),'No se identificó Buscar medida.');
  const cambiar=async(x,v,actualiza)=>{
    if(x.value===v)return;
    const anterior=p.options[0];
    x.value=v;
    x.dispatchEvent(new Event('change',{bubbles:true}));
    if(actualiza){
      const limite=Date.now()+7000;
      while(p.options[0]===anterior||p.options[0]?.value!=='-1'){
        check(Date.now()<limite,'No se comprobó la actualización de programas. Usa la búsqueda manual.');
        await new Promise(resolve=>setTimeout(resolve,100));
      }
    }
    check(x.value===v&&consulta()===f,'La vista cambió durante la búsqueda.');
  };
  await cambiar(t,court,m.value!=='0');
  await cambiar(m,mod,true);
  await cambiar(tipo,'1',false);
  check(t.value===court&&m.value===mod&&p.value==='-1'&&tipo.value==='1'&&!filtros(f).length&&consulta()===f&&
    btn.form===f&&ver(btn)&&!btn.disabled&&norm(btn.value)==='BUSCAR MEDIDA','Comprueba filtros y programa general en SITFA.');
  btn.click();
  return true;
}
globalThis.RusNav={consulta,buscar,filtros};
})();
