"""Pruebas de reservas, errores de persistencia y límites de autorización."""
from probar import buscar, bad, registro, ventana, load, post, host, inject, js
from datetime import timedelta


def limites(p,ls,raw,subir,ejecutar,procesar,exportar,verificar,descargas,hoy,ctx):
    subir(raw)
    assert len(descargas)==0
    r=p.evaluate("cola[0]")
    f=ctx.new_page()
    url,form=ventana(r)
    def form_con_fecha(fecha):
        return form.replace('01/01/2025',fecha)
    antes=(hoy-timedelta(days=1)).strftime('%d/%m/%Y')
    ahora=hoy.strftime('%d/%m/%Y')
    load(f,url,form_con_fecha(antes).replace('<td>---</td>',f'<td>{ahora} 12:15</td>',1))
    a=buscar(f,'inspeccionar',r)
    assert a['tipo']=='limpia' and a['tribunal']
    load(f,url,form_con_fecha('31/02/2026'))
    assert buscar(f,'inspeccionar',r)['tipo']=='error'
    load(f,url,form_con_fecha(ahora).replace('<td>Informes</td>','<td>Cumplimiento</td>'))
    a=buscar(f,'inspeccionar',r)
    assert a['tipo']=='hoy' and a['evidencia'][0]['stage']=='CUMPLIMIENTO'
    bad(buscar(f,'preparar',r,a),'aprobación')
    bad(buscar(f,'preparar',r,dict(a,aprobacion=a['huella'],day='2020-01-01')),'día')
    assert f.evaluate("!altas&&!document.querySelector('textarea').value")
    load(f,url,form_con_fecha(ahora).replace('Estudio anterior',r['text']))
    assert buscar(f,'inspeccionar',r)['tipo']=='duplicado'
    f.close()
    print('OK actividad del centro, del tribunal, fecha inválida, vencimiento del permiso y duplicado')
    # El documento cambia aunque la URL sea idéntica.
    ls.evaluate("document.querySelector('tbody tr td').textContent='Otro'")
    procesar()
    assert 'cambió' in p.inner_text('#aviso') and p.evaluate('!calls.length&&!abiertas.length')
    ejecutar('#cruzar')
    p.evaluate("""async()=>{
      const [a,b,c]=cola;
      db[await diario(a)]={estado:'reservada'};
      db[await diario(b)]={estado:'comprobada',huella:await hash(b.text),n:b.n,origen:sesion.id,recibo:'demo'};
      db[await diario(c)]={estado:'comprobada',huella:await hash(c.text),recibo:'sin-origen'};
    }""")
    subir(raw)
    assert p.evaluate("sesion.estado(2)==='incierta'&&sesion.estado(8)==='confirmada'&&sesion.estado(9)==='pendiente'")
    p.evaluate("db[sesion.slot].token='otro-panel'")
    procesar()
    assert 'otra ventana' in p.inner_text('#aviso') and p.evaluate('!calls.length')
    p.evaluate("()=>{window.db={};window.duplicada=false}")
    subir(raw)
    p.evaluate("()=>{window.copiar=sesion.libro.copia;sesion.libro.copia=async()=>{throw Error('Libro incompatible')}}")
    procesar()
    assert not p.evaluate("calls.length") and 'incompatible' in p.inner_text('#aviso')
    p.evaluate("()=>{sesion.libro.copia=copiar;window.setOriginal=chrome.storage.local.set;chrome.storage.local.set=async()=>{throw Error('Sin espacio')}}")
    ejecutar('#cruzar')
    procesar()
    assert not p.evaluate("calls.length") and 'Sin espacio' in p.inner_text('#aviso')
    p.evaluate("""()=>{chrome.storage.local.set=async o=>{
      if(Object.values(o).some(x=>x.estado==='comprobada'))throw Error('Sin espacio');
      return setOriginal(o);
    }}""")
    ejecutar('#cruzar')
    procesar()
    assert p.evaluate('sesion.emergencia&&calls.length===1&&sesion.marcas.has(2)')
    assert len(descargas)==0
    copia=exportar()
    verificar(raw,copia,[2])
    print('OK recibos heredados, conflicto entre paneles, fallo de copia, bloqueo antes del envío y copia de emergencia')
    page=ctx.new_page()
    page.goto(host+'/SITFAWEB/InformesViewAccion.do')
    page.set_content(ls.content())
    inject(page)
    assert buscar(page,'detectar')=='consulta'
    page.evaluate("""()=>{
      const f=document.forms[0];
      f.insertAdjacentHTML('beforeend','<input name="ROL_Causa"><select name="ERA_Causa"><option value="2026">2026</option></select><select name="COD_CentroResidencial"><option value="-1">...</option></select><input name="irAccion" type="submit" value="Buscar medida">');
      window.busquedas=0;f.onsubmit=e=>{e.preventDefault();window.busquedas++};
    }""")
    bad(buscar(page,'buscar',dict(court='992',mod='2')),'tribunal')
    page.fill('[name=ROL_Causa]','123')
    bad(buscar(page,'buscar',r),'filtros')
    page.fill('[name=ROL_Causa]','')
    page.evaluate("""document.forms[0].insertAdjacentHTML('beforeend','<input name="irAccion" type="submit" value="Buscar medida">')""")
    bad(buscar(page,'buscar',r),'Buscar medida')
    assert page.evaluate('busquedas')==0
    page.evaluate('document.querySelectorAll("input[type=submit]")[1].remove()')
    assert buscar(page,'buscar',r) and page.evaluate('busquedas')==1
    page.evaluate("path=>history.replaceState({},'',path)",post)
    page.evaluate('document.querySelector("tbody").replaceChildren()')
    assert buscar(page,'vista')['data']==[]
    print('OK vista inicial, tribunal ausente, año por defecto, filtro activo, botón ambiguo y resultado vacío')
