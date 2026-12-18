"""Datos de prueba generados en memoria. No abre el sitio institucional."""
from probar import *
from openpyxl import load_workbook
from openpyxl.styles import PatternFill
from zipfile import ZipFile

def preparar(hoy):
    html,raw=fixture(hoy)
    w=load_workbook(io.BytesIO(base64.b64decode(raw)))
    s=w.active
    s['AO1']='OBSERVACION'
    s['P1']='Otro'
    for i in range(2,65):
        s['AO'+str(i)]=s['P'+str(i)].value
        s['P'+str(i)]=None
        s['AQ'+str(i)]=i
        if i>11:s['AP'+str(i)]=1
    s['AQ1']='CC aparte'
    s['AP2'].fill=PatternFill('solid',fgColor='FFFF99')
    s['AP3']='1'
    s['AP4']=1
    s['AP5']=0
    s['H6']=777
    s['G7']='RES';s['J7']=91919
    s.row_dimensions[8].hidden=True
    s['Q8']='=1+1'
    s['AP11']='=0'
    s.auto_filter.ref='A1:AQ64'
    s.freeze_panes='B2'
    w.create_sheet('Resumen')['A1']='=SUM(INFORMES!AP2:AP64)'
    w.create_sheet('Notas')['A1']='No tocar'
    b=io.BytesIO();w.save(b)
    return html,b.getvalue()

def verificar(a,b,filas):
    with ZipFile(io.BytesIO(a)) as x,ZipFile(io.BytesIO(b)) as y:
        assert not y.testzip() and x.namelist()==y.namelist()
        assert all(x.read(n)==y.read(n) for n in x.namelist() if n!='xl/worksheets/sheet1.xml')
    u,v=[load_workbook(io.BytesIO(z)).active for z in [a,b]]
    assert v.freeze_panes==u.freeze_panes and v.auto_filter.ref==u.auto_filter.ref
    assert v.row_dimensions[8].hidden and v['AP2'].style_id==u['AP2'].style_id
    diff=[c.coordinate for row in v for c in row if c.value!=u[c.coordinate].value]
    assert diff==['AP'+str(i) for i in filas],diff
    assert all(v[k].value==1 and v[k].data_type=='n' for k in diff)
    print('OK diferencias exactas',diff)

with sync_playwright() as pw:
    browser=pw.chromium.launch(channel="chrome",headless=True,args=["--disable-crash-reporter","--disable-crashpad","--disable-gpu"])
    ctx=browser.new_context(service_workers="block",accept_downloads=True)
    ctx.route('**/*',lambda route:route.fulfill(status=200,body='<html></html>',content_type='text/html') if route.request.url.startswith(host+'/') else route.abort())
    p=ctx.new_page();p.set_default_timeout(8000)
    p.on('pageerror',lambda e:print("Error en panel",e))
    p.goto(host+'/lote.html?tab=1')
    p.set_content((root/'lote.html').read_text('utf-8').split('<script')[0])
    for style in ['panel','lote']:p.add_style_tag(content=(root/(style+'.css')).read_text('utf-8'))
    p.add_script_tag(content=js('reglas'))
    hoy=date.fromisoformat(p.evaluate('R25.today()'))
    listado,raw=preparar(hoy)
    def abrir(name,path,source):
        with p.expect_popup() as ctxpop:
            p.evaluate("([name,path])=>{window[name]=window.open(path)}",[name,host+path])
        x=ctxpop.value;x.wait_for_load_state();x.set_content(source);inject(x)
        return x
    ls=abrir('lista',post,listado)
    ficha=abrir('ficha',pop,'<div></div>')
    form=ventana(dict(court='991',cause='1',entry='1000'))[1]
    p.evaluate(r"""([form,post,reg])=>{
        window.abiertas=[];window.avisos={};window.generacion=0;
        window.db={};window.calls=[];window.doble=false;window.duplicada=true;
        window.chrome.tabs={
          query:async()=>[],
          create:async({url})=>{
            const q=new URL(url).searchParams;
            ficha.document.open();ficha.document.write(form);ficha.document.close();
            ficha.history.replaceState({},'',url);
            for(const k of ['COD_Tribunal','CRR_IdCausa','ID_Ingreso','TIP_Consulta'])ficha.document.getElementsByName(k)[0].value=q.get(k);
            ficha.document.getElementsByName('tipo_popUp')[0].value='';
            if(q.get('ID_Ingreso')==='1007'&&window.duplicada){
              ficha.document.getElementsByName('HOBS_Centro_77')[0].value=window.texto9;
            }
            const id=q.get('ID_Ingreso');abiertas.push(id);
            const info=avisos[id];
            if(info){
              ficha.document.querySelectorAll('#TablaInforme tr')[1].cells[2].textContent=info.fecha||reg.match(/\d{2}\/\d{2}\/\d{4}/)[0];
              ficha.document.getElementsByName('HOBS_Centro_77')[0].value=info.text;
            }
            return {id:2};
          },
          get:async id=>({id,status:'complete',url:ficha.location.href}),
          remove:async()=>{}
        };
        window.chrome.storage={local:{get:async k=>k?{[k]:db[k]}:{...db},set:async o=>Object.assign(db,o)}};
        window.chrome.scripting={executeScript:async ({target,files,func,args})=>{
          if(files)return [];
          const remote=target.tabId===1?lista:ficha;
          if(!args)return [{documentId:remote.location.pathname+generacion,result:await remote.RusSitfa.operacion('detectar')}];
          try{
            const out=await remote.RusSitfa.operacion(...args);
            if(args[0]==='guardar'){
              const r=args[1];calls.push(r.n);
              if(window.parar)document.getElementById('detener').click();
              if(ficha.altas!==1)throw Error('Fallo de simulación');
              ficha.history.replaceState({},'',post);
              const insertar=i=>ficha.document.querySelector('tbody').insertAdjacentHTML('beforeend',reg.replaceAll('9999',String(i)).replace('TEXTO',r.text));
              insertar(91);if(window.doble&&r.n===8)insertar(92);
            }
            return [{result:{ok:true,data:out}}];
          }catch(e){return [{result:{ok:false,error:e.message}}]}
        }};
    }""",[form,post,registro(9999,'TEXTO',hoy.strftime('%d/%m/%Y'))])
    # document.open() conserva el mundo de la ventana, restituir los módulos para cada navegación simulada.
    p.evaluate("""scripts=>{let crear=chrome.tabs.create;chrome.tabs.create=async opts=>{
      const t=await crear(opts);for(const s of scripts){const el=ficha.document.createElement('script');el.textContent=s;ficha.document.body.append(el)}return t;
    }}""",[js(n) for n in ['reglas','formulario','sitfa']])
    for name in ['excel','sitfa','puente','sesion','motor','lote']:p.add_script_tag(content=js(name))
    p.evaluate("s=>{window.texto9=s}",load_workbook(io.BytesIO(raw)).active['AO9'].value)
    p.bring_to_front()
    descargas=[]
    p.on('download',lambda d:descargas.append(d))
    def listo():
        p.wait_for_function("!enCurso",timeout=90000)
        print(p.inner_text('#aviso')[:150])
    def subir(data):
        p.locator('#libro').set_input_files({'name':'Informes.xlsx','mimeType':'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet','buffer':data})
        if p.is_visible('#dialogo'):p.click('#aceptar')
        listo()
    def ejecutar(css,aceptar=False):
        total=len(descargas)
        p.click(css)
        if aceptar:p.click('#aceptar')
        listo()
        assert len(descargas)==total
    def procesar():
        p.check('#autorizar')
        ejecutar('#iniciar')
    def exportar():
        total=len(descargas)
        with p.expect_download() as evento:
            p.click('#exportar')
            if p.is_visible('#dialogo'):p.click('#aceptar')
        listo()
        assert len(descargas)==total+1
        return evento.value.path().read_bytes()
    import sys
    if '--limites' in sys.argv:
        from limites import limites
        limites(p,ls,raw,subir,ejecutar,procesar,exportar,verificar,descargas,hoy,ctx)
        browser.close()
        sys.exit(0)
    if '--sesion' in sys.argv:
        from escenario import ejecutar_sesion
        ejecutar_sesion(p,ls,raw,subir,procesar,ejecutar,exportar,verificar,descargas,listo)
        browser.close()
        sys.exit(0)
    subir(raw)
    assert p.evaluate("cola.map(r=>r.n)")==[2,8,9,10]
    assert p.locator('#items tr').count()==63
    assert '2 sin coincidencia' in p.inner_text('#resumen')
    assert p.is_disabled('#iniciar')
    procesar();b=exportar()
    assert p.evaluate('calls')==[2,8,10],p.evaluate('calls')
    verificar(raw,b,[2,8,10])
    p.click('#cruzar');listo()
    assert p.evaluate('cola.map(x=>x.n)')==[]
    assert p.evaluate('sesion.marcas.size')==3
    p.evaluate("()=>{window.db={};window.calls=[];window.doble=true;window.duplicada=false}")
    subir(raw)
    assert p.evaluate('cola.map(r=>r.n)')==[2,8,9,10],p.evaluate('cola.map(r=>r.n)')
    procesar();parcial=exportar()
    assert p.evaluate('calls')==[2,8]
    assert p.evaluate('sesion.estado(8)')=='incierta'
    verificar(raw,parcial,[2])
    ejecutar('#releer')
    assert p.evaluate("sesion.estado(8)==='incierta'&&calls.length===2")
    ficha.evaluate("document.getElementById('92').closest('tr').remove()")
    ejecutar('#releer')
    assert p.evaluate("sesion.estado(8)==='confirmada'&&calls.length===2")
    p.click('#cruzar');listo()
    assert p.evaluate('cola.map(x=>x.n)')==[9,10]
    p.evaluate('()=>{window.db={};window.calls=[];window.doble=false}')
    subir(b)
    assert p.evaluate('cola.map(x=>x.n)')==[9]
    subir(parcial)
    assert p.evaluate('cola.map(x=>x.n)')==[8,9,10]
    p.evaluate('()=>{window.parar=true}')
    procesar()
    assert p.evaluate('calls')==[8] and 'detenido' in p.inner_text('#aviso')
    stop=exportar();verificar(parcial,stop,[8])
    p.evaluate('()=>{window.parar=false;window.calls=[]}')
    w=load_workbook(io.BytesIO(raw));w.active['AP1']='COLUMNA DISTINTA'
    buf=io.BytesIO();w.save(buf);subir(buf.getvalue())
    assert 'AP1' in p.inner_text('#aviso') and p.evaluate('calls')==[]
    for k,modo,sigla in [('1','RES','REM'),('3','FAE','FAE'),('4','DCE','DCE')]:
        w=load_workbook(io.BytesIO(raw));s=w.active
        for j in range(3,65):s['AP'+str(j)]=1
        s['G2']=modo;s['E2']=s['E2'].value.replace('AFT',sigla)
        s['AO2']=s['AO2'].value.replace('AFT',sigla)
        if modo=='DCE':
            s['N2']='["INFORMES.I02_POR_VENCER_DCE"]'
            s['AO2']=s['AO2'].value.replace('próximo informe de avance vence el','informe diagnóstico debe ser remitido a más tardar el')
        buf=io.BytesIO();w.save(buf)
        ls.set_content(listado.replace('value="2">Ambulatorio','value="'+k+'">'+modo).replace('AFT',sigla))
        inject(ls)
        p.evaluate('()=>{window.db={};window.calls=[]}')
        subir(buf.getvalue())
        assert p.evaluate('cola.map(r=>r.n)')==[2]
        procesar();output=exportar()
        assert p.evaluate('calls')==[2]
        verificar(buf.getvalue(),output,[2])
        print('OK modalidad',modo)
    # 21 ingresos únicos en pantalla, 20 con diferencias de presentación.
    w=load_workbook(io.BytesIO(raw));s=w.active
    for j in range(2,23):
        s['G'+str(j)]='DCE'
        s['H'+str(j)]=991
        s['J'+str(j)]=998+j
        s['AP'+str(j)]=None
        if j>2:
            for col,v in {'A':'RIT distinto','C':'','D':'Otra presentación','E':'DCE - Otro','F':'01/01/2010','L':0,'N':'["I02","OTRA"]','O':'PENDIENTE','AO':'Observación de prueba '+str(j)}.items():
                s[col+str(j)]=v
    vista=listado.replace('value="2">Ambulatorio','value="4">DCE').replace('AFT','DCE')
    ls.set_content(vista);inject(ls)
    ls.evaluate("()=>{while(document.querySelector('tbody').rows.length>21)document.querySelector('tbody').deleteRow(-1)}")
    p.evaluate('()=>{window.db={};window.calls=[]}')
    buf=io.BytesIO();w.save(buf);subir(buf.getvalue())
    assert p.locator('#items tr').count()==21 and '21 para registrar' in p.inner_text('#resumen')
    assert p.evaluate('cola.map(x=>x.n)')==list(range(2,23))
    assert p.evaluate('cola.every(x=>x.flag==="1"&&x.mod==="4")')
    procesar();output=exportar()
    assert p.evaluate('calls')==list(range(2,23))
    verificar(buf.getvalue(),output,list(range(2,23)))
    subir(output)
    assert p.evaluate('cola.length')==0 and '21 con AP ocupada' in p.inner_text('#resumen')
    print('OK lote mixto, duplicado previo, AP, recuperación y bloqueo sin reenvío')
    browser.close()
