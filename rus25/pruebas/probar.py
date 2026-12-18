"""Prueba local, todo ficticio. Red interceptada. Python, openpyxl, Playwright, Chrome."""
import json, io, base64
from pathlib import Path
from datetime import date,timedelta
from openpyxl import Workbook
from playwright.sync_api import sync_playwright
root=Path(__file__).resolve().parents[1]/"extension"
host="https://ejemplo.invalid"
post="/SITFAWEB/InformesDAction.do"
pop="/SITFAWEB/IrPopUpInformesAccion.do"
# Grupos ficticios que conservan solo las colisiones, programa relativo y plazo del listado.
groups=[[1,1,1],[2,1,1],[3,1,3],[4,2,4],[4,2,4],[5,2,4],[5,2,4],[6,1,4],[7,2,4],[8,1,4],[9,1,4],[10,2,5],[11,1,5],[12,3,5],[13,1,5],[13,1,5],[14,4,5],[14,4,5],[15,4,5],[16,1,6],[16,1,6],[17,5,6],[18,4,6],[19,4,6],[20,2,7],[21,3,7],[22,3,7],[23,2,7],[24,1,7],[25,1,8],[25,1,8],[25,1,8],[25,1,8],[26,3,8],[27,1,8],[28,2,8],[29,1,8],[30,1,9],[31,4,9],[32,4,11],[33,4,13],[34,1,13],[35,3,13],[36,1,13],[37,1,13],[37,1,13],[38,1,15],[39,4,16],[39,4,16],[40,2,18],[40,2,18],[41,4,18],[42,4,18],[43,1,19],[44,3,19],[45,4,19],[46,2,20],[43,1,20],[47,1,21],[48,4,22],[49,4,22],[50,4,23],[51,4,23]]
def js(name):
    return (root/(name+".js")).read_text("utf-8").replace("https://familia.pjud.cl",host)
def inject(p):
    for name in ["reglas","formulario","navegacion","sitfa","excel"]:
        p.evaluate(js(name))
def load(p,path,html):
    p.goto(host+path)
    p.set_content(html)
    inject(p)
def buscar(p,cmd,r=None,before=None):
    return p.evaluate("""async ([cmd,r,prev])=>{try{return await RusSitfa.operacion(cmd,r,prev)}catch(e){return {error:e.message}}}""",[cmd,r,before])
def bad(x,word):
    assert isinstance(x,dict) and word.lower() in x.get("error","").lower(),(word,x)
def fixture(hoy):
    book=Workbook()
    ws=book.active;ws.title='INFORMES'
    ws.append(["RIT","TRIBUNAL","RUT","NOMBRE","DERIVACION","FECHA VENCIMIENTO","MODALIDAD","SITFA_TRIBUNAL_CODIGO","SITFA_CAUSA_RUS","SITFA_INGRESO_RUS","SITFA_ETAPA_RUS","SITFA_ANTIGUO_RUS","SITFA_VINCULO_ESTADO","NURUS_REGLAS","NURUS_ESTADO_REVISION","OBSERVACION","CC"])
    ws['AP1']='TT'
    html='<form name="InformesPpalForm" method="post" action="'+post+'"><input type=hidden name=COD_Lengueta value="">'
    for k,v,label in [('TIP_Consulta','2','Ambulatorio'),('COD_Tribunal_sel','991','Tribunal ficticio'),('TIP_Informe','1','Por vencer (a 25 días)')]:
        html+=f'<select name="{k}"><option value="{v}">{label}</option><option value="22">Otro</option></select>'
    html+='<table id="tablaInforme"><thead><tr>'+''.join(f'<th>{h}</th>' for h in ['RIT','Tribunal','RUT','Nombre','Tipo','Derivación','','','','','','Fec.Vencimiento','Obs'])+'</tr></thead><tbody>'
    for i,(causa,programa,delta) in enumerate(groups):
        due=hoy+timedelta(days=delta)
        fecha=f"{due.day} de "+'enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre'.split()[due.month-1]+f" de {due.year}"
        rit=f'X-{causa}-2099';rut=f'{90000000+i}-K';nombre=f'Ángela Ejemplo {i}';prog=f'AFT - Ejemplo {programa}'
        obs=f'Ángela AFT: Se remite correo al programa {prog} informando que el próximo informe de avance vence el {fecha}.'
        ws.append([rit,'Tribunal ficticio',rut,nombre,prog,due,'AMB',991,causa,1000+i,4,1,'Vinculado desde respuesta actual','["INFORMES.I02_POR_VENCER_GENERAL"]','PROPUESTA',obs,0])
        html+='<tr>'+''.join(f'<td>{x}</td>' for x in [rit,'Tribunal ficticio',rut,nombre,'Niña',prog,'','','','','',due.strftime('%d/%m/%Y')])
        html+=f"""<td><img width=16 height=16 onclick="ShowObservaciones({causa}, 991,'{1000+i}',13,4,'1');"></td></tr>"""
    ws.append(["otra"]);ws.row_dimensions[65].hidden=True
    ws.append(['=1+1'])
    b=io.BytesIO();book.save(b)
    return html+'</tbody></table></form>',base64.b64encode(b.getvalue()).decode()
def ventana(r):
    from urllib.parse import urlencode
    ctx={'COD_Tribunal':r['court'],'CRR_IdCausa':r['cause'],'ID_Ingreso':r['entry'],'COD_Etapa':'4','TIP_Consulta':'2','tipo_popUp':'13'}
    html=f'<form name="InformesPpalForm" action="{post}" method="post" onsubmit="window.altas++;return false">'
    html+=''.join(f'<input type=hidden name="{k}" value="{v}">' for k,v in ctx.items())
    html+='<table id="TablaInforme"><tr>'+''.join('<th>'+k+'</th>' for k in ['Tipo Observación','Etapa','Fecha Centro','Usuario Centro','Observación Centro','Fecha Tribunal','Usuario Tribunal','Observación Tribunal','Acción'])+'</tr>'
    html+=registro(77,'Estudio anterior','01/01/2025')+'''</table>
    <select id="COD_Estado_Detalle_Nuevo" name="COD_Estado_Detalle_Nuevo"><option value="">...</option><option value="9">Realizada</option></select>
    <span>Enviar observación al tribunal</span><input type="checkbox" name="chkBitacora" checked>
    <textarea id="GLS_ObsCentro_Nueva" name="id_Obs_centro"></textarea><input id="Txt_Cont2" name="Txt_Cont2" readonly>
    <input type="hidden" name="FLG_Valida" value="0"><input type="hidden" name="ID_Observacion">
    <input type="hidden" name="CHK_ObsTribunal">
    <input type="submit" name="irAccion" value="--Nueva obs--" onclick="return altaDemo(this.form)"><input type="button" name="volv" value="Volver">
    <div role="dialog" hidden><select name="COD_Estado_Detalle"><option value="9">Realizada</option></select>
    <textarea name="GLS_Observacion"></textarea><input type="submit" name="irAccion" value="--Editar obs--"></div></form>
    <script>
    window.altas=0;
    function altaDemo(f){
      f.CHK_ObsTribunal.value=f.chkBitacora.checked?'1':'0';
      f.COD_Estado_Detalle.value=f.COD_Estado_Detalle_Nuevo.value;
      f.GLS_Observacion.value=f.id_Obs_centro.value;
      f.ID_Observacion.value='0';f.FLG_Valida.value='0';
      return true;
    }
    </script>'''
    return pop+'?'+urlencode(ctx),html
def registro(i,s,fecha):
    fields=''.join(f'<input type=hidden name="{k}{i}" value="{v}">' for k,v in [('HOBS_Centro_',s),('HOBS_Tribunal_','---'),('HCOD_Estado_',9),('HFUN_Tribunal_',''),('HFLG_Envio_',0)])
    return f'<tr><td>Administrativa</td><td>Informes</td><td>{fecha} 13:12</td><td>Operador de prueba</td><td>Aviso...</td><td>---</td><td>---</td><td>---</td><td><img id="{i}">{fields}</td></tr>'
if __name__=='__main__':
  with sync_playwright() as pw:
    browser=pw.chromium.launch(channel="chrome",headless=True,args=["--disable-crash-reporter","--disable-crashpad","--disable-gpu"])
    ctx=browser.new_context(service_workers="block")
    ctx.route("**/*",lambda route:route.fulfill(status=200,body="<html></html>",content_type="text/html") if route.request.url.startswith(host+"/") else route.abort())
    page=ctx.new_page()
    load(page,post,"<p>Prueba</p>")
    hoy=date.fromisoformat(page.evaluate("R25.today()"))
    html,data=fixture(hoy)
    load(page,post,html)
    rows=buscar(page,'listar')
    assert len(rows)==63,rows if isinstance(rows,dict) else len(rows)
    result=page.evaluate("""async s=>{const x=await leerLibro(new File([Uint8Array.from(atob(s),c=>c.charCodeAt(0))],'demo.xlsx'));
       window.base=x.completas[0];window.vista=await RusSitfa.operacion('listar');
       return R25.cruzar(vista,x.completas).filter(x=>x.tipo==='pendiente').map(x=>x.r)}""",data)
    assert len(result)==63
    assert page.evaluate("([a,b])=>a.every(r=>RusSitfa.match(b.map(data=>({data})),r).data.key===r.key)",[result,rows])
    assert page.evaluate("""()=>{
      const test=o=>R25.cruzar([vista[0]],[{...base,o:{...base.o,...o}}])[0].tipo;
      return [{TT:'1'},{TT:'0'},{SITFAINGRESORUS:''},{SITFATRIBUNALCODIGO:'33'},{SITFACAUSARUS:'44'},
        {OBSERVACION:''},{OBSERVACION:'x'.repeat(2001)}].every(o=>test(o)!=='pendiente')&&
        [{NURUSESTADOREVISION:'EXCLUIDO'},{NURUSREGLAS:'["I02","OTRA"]'},{RIT:'OTRO',RUT:'',NOMBRE:'OTRO',DERIVACION:'OTRA'},
        {SITFAETAPARUS:'3',SITFAANTIGUORUS:'0'},{OBSERVACION:'Texto revisado.'},{FECHAVENCIMIENTO:'01/01/2020'},
        {SITFAVINCULOESTADO:'Identidad ambigua'}].every(o=>test(o)==='pendiente')&&
        R25.cruzar([vista[0]],[base,base])[0].tipo==='error'&&
        R25.cruzar([vista[0],vista[0]],[base]).every(x=>x.tipo==='error')}""")
    r=result[0]
    assert buscar(page,'contrastar',dict(r,rut='99999999K'))==True
    bad(buscar(page,'contrastar',dict(r,mod='4')),'vista')
    page.evaluate("document.querySelector('[name=TIP_Informe]').value='22'")
    bad(buscar(page,'listar'),'25')
    p=ctx.new_page();path,form=ventana(r);load(p,path,form)
    before=buscar(p,'inspeccionar',r);assert before.get("ids")==["77"],before
    assert p.evaluate("window.altas===0 && document.querySelector('textarea').value===''")
    # El listado y la URL dicen 13. SITFA admite tipo_popUp vacío en el formulario.
    full=form
    form=full.replace('name="tipo_popUp" value="13"','name="tipo_popUp" value=""')
    assert form!=full
    load(p,path,form)
    inspected=buscar(p,'inspeccionar',r)
    assert inspected==before,inspected
    assert p.evaluate("document.querySelector('[name=tipo_popUp]').value==='' && !window.altas")
    for where,source,reason in [
        (path.replace('tipo_popUp=13','tipo_popUp=12'),form,'dirección'),
        (path.replace('&tipo_popUp=13',''),form,'dirección'),
        (path+'&tipo_popUp=13',form,'dirección'),
        (path,full.replace('name="tipo_popUp" value="13"','name="tipo_popUp" value="12"'),'tipo_popUp'),
        (path,form.replace('name="tipo_popUp"','name="otro"'),'contexto'),
        (post,form,'dirección')]:
        load(p,where,source)
        bad(buscar(p,'preparar',r,before),reason)
        assert p.evaluate("!window.altas && !document.querySelector('textarea').value")
    for k in ['COD_Tribunal','CRR_IdCausa','ID_Ingreso','COD_Etapa','TIP_Consulta']:
        load(p,path,form)
        p.evaluate("k=>document.getElementsByName(k)[0].value=''",k)
        bad(buscar(p,'preparar',r,before),'contexto')
        assert not p.evaluate('window.altas')
    for code,reason in [("document.querySelector('[name=ID_Ingreso]').value='999'","contexto"),("document.querySelector('textarea').value='X'","borrador"),("document.querySelector('[name=HOBS_Centro_77]').remove()","texto completo"),("document.querySelector('[name=irAccion]').value='Grabar'","creacion"),("document.querySelector('option[value=\"9\"]').textContent='Otra'","estado")]:
        load(p,path,form);p.evaluate(code);bad(buscar(p,'preparar',r,before),reason);assert not p.evaluate('window.altas')
    for k in ('CHK_ObsTribunal','ID_Observacion','GLS_Observacion','COD_Estado_Detalle','FLG_Valida'):
        load(p,path,form)
        assert buscar(p,'preparar',r,before)==before
        p.evaluate("""k=>{const demo=window.altaDemo;window.altaDemo=f=>{demo(f);f.elements[k].value='1';return true}}""",k)
        bad(buscar(p,'guardar',r,before),k)
        assert not p.evaluate('window.altas')
    load(p,path,form)
    assert buscar(p,'preparar',r,before)==before
    assert p.evaluate("document.querySelector('[name=tipo_popUp]').value===''")
    p.evaluate("document.querySelector('[name=tipo_popUp]').value='11'")
    bad(buscar(p,'guardar',r,before),'tipo_popUp')
    assert not p.evaluate('window.altas')
    p.evaluate("document.querySelector('[name=tipo_popUp]').value=''")
    assert p.evaluate("window.altas===0 && !document.querySelector('[name=chkBitacora]').checked && document.querySelector('select').value==='9'")
    p.evaluate("document.querySelector('[name=chkBitacora]').checked=true")
    bad(buscar(p,'guardar',r,before),'destino')
    p.evaluate("document.querySelector('[name=chkBitacora]').checked=false")
    assert buscar(p,'guardar',r,before)==True and p.evaluate("window.altas")==1
    p.evaluate("document.querySelector('[name=irAccion]').click()")
    assert p.evaluate("window.altas")==1
    bad(buscar(p,'releer',r,before),'única')
    p.evaluate("s=>document.querySelector('tbody').insertAdjacentHTML('beforeend',s)",registro(78,r['text'],hoy.strftime('%d/%m/%Y')))
    assert buscar(p,'releer',r,before)=={'id':'78'}
    bad(buscar(p,'guardar',r,before),'duplicado')
    assert p.evaluate('window.altas')==1
    load(p,post,form)
    p.evaluate("s=>document.querySelector('tbody').insertAdjacentHTML('beforeend',s)",registro(78,r['text'],hoy.strftime('%d/%m/%Y')))
    assert buscar(p,'releer',r,before)=={'id':'78'}
    bad(buscar(p,'releer',dict(r,entry='9999'),before),'contexto')
    bad(buscar(p,'releer',r,dict(before,key='otra')),'identidad')
    assert not p.evaluate('window.altas')
    p.evaluate("document.querySelector('[name=HFLG_Envio_78]').value='1'")
    bad(buscar(p,'releer',r,before),'destino')
    # Reproducir la forma de la respuesta del HAR con datos inventados y saltos de Excel.
    fecha=hoy.strftime('%d/%m/%Y')
    historia=''.join(registro(i,'Gestión anterior '+str(i),'01/01/2025') for i in range(1,16))
    base15=form.replace(registro(77,'Estudio anterior','01/01/2025'),historia)
    load(p,path,base15)
    previa=buscar(p,'inspeccionar',r)
    assert len(previa['ids'])==15
    nueva=registro(16,r['text']+'\r\n',fecha)
    doble=registro(17,r['text']+'\r\n',fecha)
    load(p,post,base15.replace(historia,nueva+historia))
    assert buscar(p,'releer',r,previa)=={'id':'16'}
    load(p,post,base15.replace(historia,doble+nueva+historia))
    bad(buscar(p,'releer',r,previa),'2 entradas')
    load(p,path,base15.replace(historia,doble+nueva+historia))
    assert buscar(p,'inspeccionar',r)['tipo']=='duplicado'
    assert not p.evaluate('window.altas')
    print('OK 15 a 16, 15 a 17, CRLF, envío administrativo, alteraciones de formulario y segundo clic')
    print('OK tipo_popUp 13 y vacío, URL y campos contradictorios, cambio previo al clic, relectura POST')
    print('OK',browser.version,'| 63 cruces | Excel, exclusiones, fechas, identidad, preparación, un submit ficticio, relectura y duplicado')
    browser.close()
