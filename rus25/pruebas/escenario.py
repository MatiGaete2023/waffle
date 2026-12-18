"""Caso de integración sintético. El navegador solo consulta el origen de prueba."""
import io
from openpyxl import load_workbook


def ejecutar_sesion(p, ls, raw, subir, procesar, ejecutar, exportar, verificar, descargas, listo):
    w=load_workbook(io.BytesIO(raw))
    sheet=w.active
    grupos=[(991,4,'DCE',2,23),(992,2,'AMB',23,51),(992,3,'FAE',51,71),(991,1,'RES',71,72)]
    for tribunal,mod,modo,desde,hasta in grupos+[(991,2,'AMB',72,201)]:
        for n in range(desde,hasta):
            for k,v in {'A':f'X-{n}-2099','B':f'Juzgado {tribunal}','D':f'Caso {n}','G':modo,
                        'H':tribunal,'I':n,'J':2000+n,'AO':f'Gestión simulada {n}','AP':1 if n>=72 else None}.items():
                sheet[k+str(n)]=v
    buf=io.BytesIO()
    w.save(buf)
    libro=buf.getvalue()
    p.evaluate("""()=>{
      window.calls=[];window.abiertas=[];window.db={};window.duplicada=false;window.doble=false;
      window.avisos={2004:{text:'Aviso previo A'},2005:{text:'Aviso previo B'},2006:{text:'Aviso previo C'}};
      window.consultas=0;
    }""")
    ls.evaluate("""grupos=>{
      const f=document.forms[0],t=f.COD_Tribunal_sel,m=f.TIP_Consulta;
      t.replaceChildren(new Option('Juzgado 991','991',true,true),new Option('Juzgado 992','992'));
      m.replaceChildren(...['RES','AMB','FAE','DCE'].map((s,i)=>new Option(s,String(i+1),i===3,i===3)));
      const programa=document.createElement('select');
      programa.name='COD_CentroResidencial';f.prepend(programa);
      const recargar=()=>programa.replaceChildren(new Option('...','-1',true,true),new Option('Ejemplo','310'));
      m.onchange=t.onchange=recargar;recargar();
      const tabla=document.querySelector('tbody'),modelo=tabla.rows[0].cloneNode(true);
      const mostrar=()=>{
        for(const s of [t,m]){const val=s.value;for(const o of s.options)o.defaultSelected=o.value===val;s.value=val}
        tabla.replaceChildren();
        const grupo=grupos.find(x=>x[0]===+t.value&&x[1]===+m.value);
        if(!grupo)return;
        for(let n=grupo[3];n<grupo[4];n++){
          const tr=modelo.cloneNode(true);
          tr.cells[0].textContent='X-'+n+'-2099';
          tr.cells[3].textContent='Caso '+n;
          tr.querySelector('img').setAttribute('onclick',"ShowObservaciones("+n+","+t.value+",'"+(2000+n)+"',13,4,'1');");
          tabla.append(tr);
        }
      };
      const btn=document.createElement('input');
      btn.name='irAccion';btn.type='submit';btn.value='Buscar medida';
      f.append(btn);f.onsubmit=e=>{e.preventDefault();mostrar();opener.generacion++;opener.consultas++};
      mostrar();
    }""",grupos)
    subir(libro)
    inicio=len(descargas)
    assert p.evaluate('sesion.conteo().total===199 && sesion.conteo().previa===129 && cola.length===21')
    for n in (2,3):
        ejecutar(f'tr[data-fila="{n}"] input')
    assert p.evaluate('cola.length===19')
    p.check('#autorizar')
    p.fill('#buscar','CASO 4')
    assert not p.is_checked('#autorizar')
    ejecutar('#ninguna')
    assert p.evaluate('cola.length===18')
    ejecutar('#todas')
    p.fill('#buscar','')
    ejecutar('#cruzar')
    assert p.evaluate('cola.length===19')
    procesar()
    assert p.evaluate('calls')==list(range(7,23)),p.inner_text('#aviso')
    assert p.evaluate("!abiertas.includes('2002')&&!abiertas.includes('2003')")
    assert p.locator('#historial input').count()==3
    p.locator('#historial input').nth(0).check()
    p.locator('#historial input').nth(1).check()
    p.evaluate("avisos[2005].text='Edición bajo el mismo identificador'")
    ejecutar('#aprobar',True)
    assert p.evaluate('calls.slice(16)')==[4]
    assert 'Edición bajo' in p.inner_text('#historial')
    p.locator('#historial input').first.check()
    ejecutar('#aprobar',True)
    assert p.evaluate('calls.slice(16)')==[4,5]
    assert p.evaluate("sesion.estado(6)==='hoy'&&sesion.marcas.size===18")
    print('OK aprobaciones por grupo, una invalidada, dos exclusiones y una pendiente')
    def navegar(v):
        p.select_option('#grupo',v)
        n=p.evaluate('calls.length')
        ejecutar('#ir')
        assert p.evaluate('calls.length')==n
        assert p.evaluate('contexto?.v.court+"|"+contexto?.v.mod')==v,p.inner_text('#aviso')
    navegar('992|2')
    assert p.evaluate('cola.length')==28
    procesar()
    assert p.evaluate('sesion.marcas.size')==46
    # Se restaura el archivo en otra vista sin conservar objetos de la sesión.
    p.evaluate('()=>{limpiarVista();sesion=null}')
    subir(libro)
    assert p.evaluate("sesion.marcas.size===46 && sesion.estado(2)==='excluida' && sesion.estado(6)==='hoy'")
    navegar('992|3')
    procesar()
    navegar('991|1')
    p.click('#items summary')
    ejecutar('text=Registrar solo esta',True)
    assert p.evaluate('calls.length===67 && new Set(calls).size===67 && consultas===3')
    assert len(descargas)==inicio
    assert p.evaluate('!JSON.stringify(db).includes("Gestión simulada")&&!JSON.stringify(db).includes("Aviso previo")')
    p.click('#exportar');p.click('#cancelar')
    assert len(descargas)==inicio
    copia=exportar()
    assert len(descargas)==inicio+1
    verificar(libro,copia,[4,5]+list(range(7,72)))
    assert sum(c.value==1 for c in load_workbook(io.BytesIO(copia)).active['AP'])==196
    assert p.evaluate('calls.length')==67
    subir(copia)
    assert p.evaluate('sesion.conteo().previa===196 && cola.length===0')
    print('OK 199 filas, 67 registros, 196 TT, 3 AP vacías, 1 descarga')
