// Pantallas del prototipo. Datos 100 % ficticios (RIT año 2099, nombres «Ejemplo», correos @ejemplo.cl).

const ESTACIONES = [
  { n: 1, ico: 'descargar', v: 'Descargar', sub: 'Descargador SITFA', id: 'descargador' },
  { n: 2, ico: 'revisar', v: 'Revisar', sub: 'Trabajo · Espera', id: 'trabajo' },
  { n: 3, ico: 'comunicar', v: 'Comunicar', sub: 'Correos', id: 'correos' },
  { n: 4, ico: 'resolver', v: 'Resolver', sub: 'Resoluciones', id: 'resoluciones' },
  { n: 5, ico: 'cerrar', v: 'Cerrar', sub: 'Resultados', id: 'cierre' },
];
const PEND_DIA = {
  descargador: ['hecha', '18 consultas', 'ok'],
  trabajo: ['', '15 por revisar', 'alerta'],
  correos: ['', '2 por completar', 'alerta'],
  resoluciones: ['', '3 proyectos', ''],
  cierre: ['', '—', ''],
};

function rail(actual, estados = PEND_DIA, opts = {}) {
  const hechas = ESTACIONES.filter(e => estados[e.id][0] === 'hecha').length;
    const est = ESTACIONES.map(e => {
    const [st, pend, tono] = estados[e.id];
    const cls = (e.id === actual ? 'actual ' : '') + (st === 'hecha' && e.id !== actual ? 'hecha' : '');
    const nodo = st === 'hecha' && e.id !== actual ? ico('visto', 's14') : (e.id === actual ? e.n : e.n);
    return `<div class="est ${cls}"><span class="nodo">${nodo}</span><span style="min-width:0"><span class="l1"><span class="v">${e.v}</span><span class="pend ${tono}">${pend}</span></span><span class="sub">${e.sub}</span></span></div>`;
  }).join('');
  const item = (id, i, t, cnt = '') => `<div class="r-item ${actual === id ? 'on' : ''}">${ico(i)}<span>${t}</span>${cnt ? `<span class="cnt">${cnt}</span>` : ''}</div>`;
  return `<aside class="rail">
    <div class="marca">${dp2()}<span><b>Flow</b><small>Seguimiento CSMP · 2.13.4</small></span></div>
    ${item('inicio', 'inicio', 'Inicio')}
    <div class="r-sec"><span>Tu jornada</span><span class="mono">${opts.fecha || 'mié 17 dic'}</span></div>
    <div class="estaciones"><span class="lleno"></span>${est}</div>
    <div class="r-sec"><span>Informes del mes</span><span class="mono">dic</span></div>
    ${item('meta4', 'meta4', 'Meta 4', opts.meta4 || 'corte 31')}
    ${item('residencia', 'residencia', 'Residencia', opts.resid || 'paso 2/3')}
    <div class="r-sec"><span>Resguardo</span></div>
    ${item('contactos', 'contactos', 'Contactos', '24')}
    ${item('anonimizador', 'anonimizador', 'Anonimizador')}
    ${item('ajustes', 'ajustes', 'Ajustes')}
    <div class="garantias"><header>${ico('escudo', 's16')}Modo seguro</header><ul>
      <li>Solo lee RUS y SATURNO; nunca escribe.</li><li>Correos quedan en Borradores; no envía.</li><li>CC fijo a la UCC en cada borrador.</li></ul></div>
    <div class="rail-pie"><span class="btn sm">${ico(document.documentElement.classList.contains('dark') ? 'sol' : 'luna', 's16')}${document.documentElement.classList.contains('dark') ? 'Claro' : 'Oscuro'}</span><span class="btn sm">${ico('teclado', 's16')}<span class="kc">Ctrl K</span></span></div>
  </aside>`;
}
function barraSup(miga, accion = '', archivo = '') {
  return `<header class="top"><div class="miga">${miga}</div>${archivo}
    <div class="buscar">${ico('buscar', 's16')}<span>Buscar RIT, NNA o acción…</span><span class="kc">Ctrl K</span></div>${accion}</header>`;
}
function estado(extra = '') {
  return `<footer class="estado"><span><i class="punto"></i>Extensión Integral 2.13.4 · 4 de 6 pestañas</span><span>${ico('visto', 's14')}Sesión guardada 16:42</span><span>${ico('candado', 's14')}CC fijo <span class="mono">ucc_concepcion@pjud.cl</span></span>${extra}<span class="der">Comandos <span class="kc">Ctrl K</span></span><span>Guía <span class="kc">F1</span></span></footer>`;
}
function app(actual, miga, accion, archivo, cuerpo, opts = {}) {
  return `<div class="app">${rail(actual, opts.estados, opts)}<main class="main">${barraSup(miga, accion, archivo)}<section class="cuerpo">${cuerpo}</section></main>${estado(opts.estadoExtra)}</div>${opts.extra || ''}`;
}
const paso = (n, v) => `<span class="paso">Paso ${n} de 5</span><b>${v}</b>`;
const archivoEspera = `<span class="archivo">${ico('excel', 's16')}<span class="mono">Ejemplo_ficticio_Espera.xlsx</span>· 18 filas · corte 17-12-2026</span>`;

// ---------------- datos ----------------
const FILAS = [
  ['p', 'P-100-2099', 'Sofía Ejemplo Uno', 'PRM Ficticio Laja', 'Laja', 0, 'Sin consultar', 'Medida revisada, a la espera de ingreso efectivo…', '—'],
  ['p', 'X-100-2099', 'Matías Ejemplo Dos', 'DCE Ficticio Biobío', 'Mulchén', 13, '06-12-2026 *', 'Ingreso ordenado el 12-11; audiencias 03-12 y 31-12…', 'correo'],
  ['p', 'X-101-2099', 'Valentina Ejemplo Tres', 'FAE Ficticio Costa', 'Tomé', 26, '29-11-2026', 'Ingreso efectivo pendiente; se oficia al programa…', 'NOMENCL'],
  ['c', 'X-102-2099', 'Isidora Ejemplo Cinco', 'PIE Ficticio Norte', 'Tomé', 52, '15-11-2026', 'Alcanzó mayoría de edad: requiere tu criterio', '—'],
  ['v', 'P-101-2099', 'Benjamín Ejemplo Cuatro', 'RFA Ficticia Sur', 'Laja', 39, '22-11-2026', 'Supera 30 días en espera; se reitera oficio…', '2 acc.'],
  ['x', 'X-102-2099', 'Tomás Ejemplo Seis', 'OPD Ficticia Centro', 'Mulchén', 65, 'Sin consultar', 'Derivación OPD: fuera del seguimiento CSMP', '—'],
  ['p', 'P-103-2099', 'Agustina Ejemplo Siete', 'PRM Ficticio Laja', 'Laja', 78, '01-11-2026', 'Supera 60 días: informar al tribunal…', '2 acc.'],
  ['c', 'X-103-2099', 'Vicente Ejemplo Ocho', 'DCE Ficticio Biobío', 'Mulchén', 1, '09-12-2026', 'Mayoría de edad próxima: requiere tu criterio', '—'],
  ['v', 'X-104-2099', 'Florencia Ejemplo Nueve', 'FAE Ficticio Costa', 'Tomé', 14, '02-12-2026', 'Medida revisada; se remite correo al programa…', 'correo'],
  ['p', 'P-104-2099', 'Martín Ejemplo Diez', 'RFA Ficticia Sur', 'Laja', 27, '25-11-2026 *', 'Próximo a umbral de 30 días; se consulta…', 'correo'],
  ['p', 'X-105-2099', 'Emilia Ejemplo Once', 'PIE Ficticio Norte', 'Tomé', 40, 'Sin consultar', 'Supera 30 días en espera; se reitera oficio…', 'correo'],
  ['p', 'X-106-2099', 'Joaquín Ejemplo Trece', 'DCE Ficticio Biobío', 'Mulchén', 79, '28-10-2026', 'Supera 60 días: informar al tribunal…', '1 corr.'],
];
const EST = { p: ['Propuesta', ''], c: ['Tu criterio', 'amber'], v: ['Visada', ''], x: ['Excluida', 'gray'] };
function estadoCelda(k) {
  const [t, c] = EST[k];
  if (k === 'v') return `<span class="est-c c-acc">${ico('visto', 's14')}${t}</span>`;
  return `<span class="est-c ${c === 'amber' ? 'c-amb' : c === 'gray' ? 'c-mut' : ''}"><i class="punto ${c}"></i>${t}</span>`;
}
const cols = ws => `<colgroup>${ws.map(w => `<col style="width:${w}">`).join('')}</colgroup>`;
function tablaTrabajo(sel = 1, n = 11, visadaSel = false) {
  const rows = FILAS.slice(0, n).map((f, i) => {
    const k = i === sel && visadaSel ? 'v' : f[0];
    const dias = f[5] >= 60 ? `<span class="c-red">${f[5]}</span>` : f[5] >= 30 ? `<span class="c-amb">${f[5]}</span>` : f[5];
    const obs = f[6].startsWith('Sin') ? `<span class="c-mut">Sin consultar</span>` : f[6].endsWith('*') ? `<span class="mono c-amb" style="font-size:11.5px">${f[6].replace(' *', '')} ◐</span>` : `<span class="mono" style="font-size:11.5px">${f[6]}</span>`;
    const sal = f[8] === '—' ? '<span class="c-mut">—</span>' : f[8] === 'correo' ? `<span class="c-acc">${ico('comunicar', 's16')}</span>` : `<span class="tag">${f[8]}</span>`;
    return `<tr class="${i === sel ? 'sel' : ''} ${f[0] === 'x' ? 'c-mut' : ''}"><td>${estadoCelda(k)}</td>
      <td><div class="nna"><b class="mono" style="font-size:12px">${f[1]}</b><small>${f[4]}</small></div></td>
      <td><div class="nna"><b>${f[2]}</b><small>${f[3]}</small></div></td>
      <td class="r num">${dias}</td><td>${obs}</td><td style="color:var(--muted)">${f[7]}</td><td class="r">${sal}</td></tr>`;
  }).join('');
  return `<table>${cols(['112px', '96px', '178px', '46px', '112px', 'auto', '70px'])}<thead><tr><th>Estado</th><th>RIT · tribunal</th><th>NNA · programa</th><th class="r">Días</th><th>Últ. obs. centro</th><th>Observación propuesta</th><th class="r">Salida</th></tr></thead><tbody>${rows}</tbody></table>`;
}
function avanceTrabajo() {
  return `<div class="avance"><div class="barra"><i style="flex:2;background:var(--accent)"></i><i style="flex:11;background:color-mix(in srgb,var(--accent) 38%,var(--card))"></i><i style="flex:2;background:var(--amber)"></i><i style="flex:3;background:var(--border-strong)"></i></div>
  <div class="leyenda"><span class="on"><b>18</b> registros</span><span>${ico('visto', 's14 c-acc')}<b>2</b> visadas</span><span><i class="punto" style="opacity:.45"></i><b>11</b> propuestas</span><span><i class="punto amber"></i><b>2</b> tu criterio</span><span><i class="punto gray"></i><b>3</b> excluidas</span><span class="der">Avance <b>2 de 15</b> · las excluidas no cuentan</span></div></div>`;
}

// ---------------- pantallas ----------------
const PANTALLAS = {};

PANTALLAS.inicio = () => app('inicio', '<b>Inicio</b>', `<span class="btn pri">${ico('carpeta', 's16')}Abrir Excel o ZIP<span class="kc">Ctrl O</span></span>`, '', `
  <div style="display:grid;grid-template-columns:1fr 420px;align-items:center;gap:8px;margin-top:-4px">
    <div><div class="eyebrow">${ico('reloj', 's14')}miércoles 17 de diciembre · 16:42</div>
      <h1 style="font:600 44px/1.05 var(--f-display);letter-spacing:-.02em;font-variation-settings:'opsz' 96">Buenas tardes.</h1>
      <p style="font-size:17px;line-height:1.5;margin-top:10px;max-width:600px;color:var(--muted)">Tienes <b style="color:var(--text)">45 casos</b> en seguimiento. <b class="c-amb">2 necesitan tu criterio</b> antes de comunicar, y hay <b style="color:var(--text)">6 borradores</b> esperando destinatario o guardado.</p>
      <div class="fila" style="margin-top:18px"><span class="btn pri">${ico('revisar', 's16')}Seguir en Revisar · Espera</span><span class="btn">${ico('descargar', 's16')}Descargar desde SITFA</span><span class="btn ghost">${ico('ojo', 's16')}Probar con el ejemplo ficticio</span></div></div>
    <div style="justify-self:end;margin-right:-10px">${ILUS.portada(410)}</div>
  </div>
  <div class="panel" style="padding:16px 18px 14px">
    <div class="fila" style="justify-content:space-between;margin-bottom:12px"><span class="h2">${ico('hilo', 's20')}Tu jornada en cinco estaciones</span><span class="lbl">El hilo avanza solo cuando cierras cada estación</span></div>
    <div style="display:grid;grid-template-columns:repeat(5,1fr);gap:0;position:relative">
      <div style="position:absolute;left:10%;right:10%;top:17px;border-top:2px dashed var(--hilo);opacity:.8"></div>
      <div style="position:absolute;left:10%;width:20%;top:16px;height:4px;border-radius:2px;background:var(--hilo)"></div>
      ${[
        ['descargar', 'Descargar', 'Paquete del 17-dic listo', '18 consultas · 0 fallidas', 'hecha'],
        ['revisar', 'Revisar', '13 propuestas · 2 tu criterio', 'Espera 0 % · Cumpl. 0 %', 'actual'],
        ['comunicar', 'Comunicar', '6 borradores preparados', '2 sin destinatario', 'alerta'],
        ['resolver', 'Resolver', '3 proyectos Word', 'fecha masiva 22-12', ''],
        ['cerrar', 'Cerrar', 'Resumen y «para mañana»', 'se abre al terminar', ''],
      ].map(([i, v, a, b, st], k) => `<div style="text-align:center;position:relative;padding:0 8px">
        <div style="width:36px;height:36px;margin:0 auto 9px;border-radius:50%;display:grid;place-items:center;${st === 'hecha' ? 'background:var(--accent);color:#fff' : st === 'actual' ? 'background:var(--hilo);color:#fff;box-shadow:0 0 0 5px var(--hilo-soft)' : 'background:var(--card);border:1.5px solid var(--border-strong);color:var(--muted)'}">${st === 'hecha' ? ico('visto', 's16') : ico(i, 's16')}</div>
        <div style="font-weight:600">${k + 1} · ${v}</div><div style="font-size:12.5px;margin-top:2px">${a}</div><div class="mono" style="font-size:11px;margin-top:2px;color:${st === 'alerta' ? 'var(--amber)' : 'var(--muted)'}">${b}</div></div>`).join('')}
    </div>
  </div>
  <div class="grid" style="grid-template-columns:1.25fr 1fr;flex:1">
    <div class="panel" style="padding:14px 18px;display:flex;flex-direction:column;gap:2px">
      <div class="fila" style="justify-content:space-between;margin-bottom:6px"><span class="h2">${ico('revisar', 's20')}Etapas RUS cargadas</span><span class="lbl">clic abre la etapa en Revisar</span></div>
      ${[['Espera', 'Ejemplo_ficticio_Espera.xlsx', 18, 2, 13, 'activa'], ['Cumplimiento', 'Ejemplo_ficticio_Cumplimiento.xlsx', 15, 4, 0, ''], ['Informes', 'Ejemplo_ficticio_Informes.xlsx', 12, 1, 25, '']].map(([e, f, a, c, pct, on]) => `
      <div class="fila" style="padding:9px 0;border-top:1px solid var(--border)"><span style="width:30px;height:30px;border-radius:8px;display:grid;place-items:center;background:${on ? 'var(--accent-soft)' : 'var(--subtle)'};color:${on ? 'var(--accent)' : 'var(--muted)'}">${ico('excel', 's16')}</span>
        <span style="flex:1"><b style="font-weight:600">${e}</b> ${on ? '<span class="tag acc" style="margin-left:4px">activa</span>' : ''}<small class="mono c-mut" style="display:block;font-size:11px">${f}</small></span>
        <span class="num c-mut" style="width:74px;text-align:right">${a} activos</span><span class="num c-amb" style="width:92px;text-align:right">${c} tu criterio</span>
        <span style="width:110px;display:flex;align-items:center;gap:8px"><span style="flex:1;height:5px;border-radius:3px;background:var(--subtle);overflow:hidden"><i style="display:block;height:100%;width:${pct}%;background:var(--accent)"></i></span><span class="num">${pct}%</span></span>${ico('siguiente', 's16 c-mut')}</div>`).join('')}
    </div>
    <div class="panel" style="padding:14px 18px;display:flex;flex-direction:column;gap:8px">
      <div class="fila" style="justify-content:space-between"><span class="h2">${ico('calendario', 's20')}Informes del mes</span><span class="lbl mono">diciembre 2026</span></div>
      <div class="fila" style="padding:9px 0;border-top:1px solid var(--border)">${ILUS.residencia(64)}<span style="flex:1"><b style="font-weight:600">Residencia</b><small class="c-mut" style="display:block;font-size:12px">Paso 2 de 3 · Revisar · 1 grupos · 2 filas duplicadas</small></span><span class="btn sm">Continuar</span></div>
      <div class="fila" style="padding:9px 0;border-top:1px solid var(--border)"><span style="width:64px;display:grid;place-items:center;color:var(--accent)">${ico('meta4', 's28')}</span><span style="flex:1"><b style="font-weight:600">Meta 4</b><small class="c-mut" style="display:block;font-size:12px">Corte 31-12 · 3 tribunales · cobertura acreditada 96 %</small></span><span class="btn sm">Abrir</span></div>
      <div class="fila" style="margin-top:auto;gap:14px;color:var(--muted);font-size:12px;border-top:1px solid var(--border);padding-top:10px"><span>Revisar <span class="kc">Ctrl 2</span></span><span>Visar fila <span class="kc">Ctrl ↵</span></span><span>Siguiente <span class="kc">↓</span></span><span>Comandos <span class="kc">Ctrl K</span></span></div>
    </div>
  </div>`);

function trabajo(oscuro = false) {
  return app('trabajo', paso(2, 'Revisar') + '<span>/</span><span>Trabajo · Espera</span>', `<span class="btn">${ico('recargar', 's16')}Actualizar desde Excel…</span><span class="btn pri">${ico('excel', 's16')}Exportar Excel</span>`, '', `
  <div class="cab"><div class="t"><h1>Trabajo <em>· Espera</em></h1><p>13 propuestas listas para visar. Flow explica cada una; tú decides.</p></div>
    <span class="seg"><span class="on">${ico('revisar', 's14')}Casos RUS</span><span>${ico('alerta', 's14')}Atención y órdenes <span class="mono">9</span></span><span>${ico('recargar', 's14')}Conciliar</span></span>
    <span class="seg"><span class="on">Espera</span><span>Cumplimiento</span><span>Informes</span></span></div>
  ${avanceTrabajo()}
  <div class="sig"><span class="ic">${ico('usuario', 's20')}</span><span class="txt"><b>Siguiente paso:</b> 2 filas necesitan tu criterio antes de comunicar. <small>Isidora Ejemplo Cinco y Vicente Ejemplo Ocho alcanzaron (o están por alcanzar) la mayoría de edad; las reglas no deciden solas.</small></span><span class="btn sm">Ver la primera ${ico('siguiente', 's14')}</span></div>
  <div class="grid" style="grid-template-columns:1fr 372px;flex:1">
    <div class="panel" style="overflow:hidden;display:flex;flex-direction:column">
      <div class="fila" style="padding:10px 12px;gap:8px"><span class="campo" style="width:270px;color:var(--muted)">${ico('buscar', 's16')}Filtrar RIT, NNA o regla<span class="kc" style="margin-left:auto">Ctrl F</span></span><span class="campo">${ico('tribunal', 's16 c-mut')}Todos los tribunales</span><span class="campo">${ico('filtro', 's16 c-mut')}Solo marcadas</span><span style="margin-left:auto" class="btn sm ghost">${ico('visto', 's14')}Visar visibles</span></div>
      ${tablaTrabajo(1, 10, oscuro)}
    </div>
    <div class="panel" style="padding:14px 16px;display:flex;flex-direction:column;gap:11px;position:relative">
      <div class="fila" style="align-items:flex-start"><div style="flex:1"><div class="fila" style="gap:6px"><span class="tag acc">${oscuro ? 'Visada · 16:44' : 'Propuesta'}</span><span class="mono c-mut" style="font-size:11px">fila 3 · Mulchén</span></div>
        <div style="font:600 19px/1.2 var(--f-display);margin-top:6px">Matías Ejemplo Dos</div><div class="mono c-mut" style="font-size:11.5px;margin-top:2px">X-100-2099 · 11.111.111-1</div></div>
        <div style="text-align:right"><div class="mono" style="font-size:26px;font-weight:600;line-height:1">13<span style="font-size:14px"> d</span></div><div class="lbl">en espera</div></div></div>
      <div class="tabs"><span class="on">Observación</span><span>¿Por qué? <span class="mono">3</span></span><span>Datos RUS</span><span>Bitácora</span></div>
      <div class="fila" style="justify-content:space-between"><span class="lbl">Texto para RUS (lo copias tú)</span><span class="lbl" style="font-size:11px"><span class="trazo rus">RUS</span> · <span class="trazo sitfa">SITFA</span></span></div>
      <div style="border:1px solid var(--border-strong);border-radius:10px;padding:10px 12px;line-height:1.55;background:var(--card)">Matías DCE: Medida revisada, a la espera de ingreso efectivo. Ingreso al programa <span class="trazo rus">DCE Ficticio Biobío</span> ordenado el <span class="trazo rus">12 de noviembre de 2026</span>. Audiencias decretadas para el <span class="trazo rus">3 y 31 de diciembre</span>. Último contacto del centro: <span class="trazo sitfa">«familia citada» 06-12</span>. Se remite correo al programa consultando fecha estimada de ingreso.</div>
      <div class="fila"><span class="btn pri" style="flex:1;justify-content:center">${ico('visto', 's16')}Visar observación<span class="kc">Ctrl ↵</span></span><span class="btn">${ico('copiar', 's16')}Copiar</span></div>
      <div style="border:1px solid var(--border);border-radius:10px;padding:10px 12px;background:var(--subtle)">
        <div class="fila" style="justify-content:space-between;margin-bottom:6px"><b style="font-weight:600;font-size:13px">¿Por qué Flow propone esto?</b><span class="mono c-mut" style="font-size:10.5px">3 reglas</span></div>
        ${[['punto', 'Hubo resolución hace 8 días; el umbral es 30.', 'E04'], ['punto', 'Programa DCE en espera: corresponde correo desde el día 0.', 'E05'], ['punto hilo', 'SITFA marca el último contacto como parcial: confírmalo.', 'BIT-01']].map(([c, t, k]) => `<div class="fila" style="align-items:baseline;gap:8px;font-size:12.5px;line-height:1.45;padding:2px 0"><i class="${c}" style="transform:translateY(-1px)"></i><span style="flex:1">${t}</span><span class="mono c-mut" style="font-size:10.5px">${k}</span></div>`).join('')}
      </div>
      <div class="fila" style="justify-content:space-between;font-size:12.5px;margin-top:auto;padding-top:10px;border-top:1px solid var(--border)"><span>${ico('comunicar', 's14 c-acc')} Sale en <b>Borrador · lista de espera</b></span><span class="c-mut">RES automático</span></div>
      ${oscuro ? '<span class="sello" style="right:30px;top:302px">VISADA</span>' : ''}
    </div>
  </div>`, { extra: oscuro ? '' : `<div class="toast">${ico('descargar', 's16')}Descarga en curso · 11 de 18 consultas · 4 pestañas<span style="opacity:.7">Ver</span></div>` });
}
PANTALLAS.trabajo = () => trabajo(false);
PANTALLAS.trabajo_oscuro = () => trabajo(true);

PANTALLAS.descargador = () => app('descargador', paso(1, 'Descargar') + '<span>/</span><span>Descargador SITFA</span>', `<span class="btn">${ico('paquete', 's16')}Paquete activo y bitácoras</span>`, '', `
  <div class="cab"><div class="t"><div class="eyebrow">${ico('candado', 's14')}Flow usa tu sesión de Chrome solo para leer · tu clave nunca pasa por Flow</div><h1>Descargar desde SITFA</h1><p>Responde tres preguntas; Flow arma las consultas y el paquete que alimenta Revisar, Meta 4 y Residencia.</p></div>
    <span class="seg"><span class="on">Configurar y empaquetar</span><span>Paquete activo y bitácoras</span></span></div>
  <div class="grid" style="grid-template-columns:1fr 380px;flex:1">
    <div style="display:flex;flex-direction:column;gap:12px;min-height:0">
      <div class="panel" style="padding:14px 18px">
        ${[['1', '¿Qué tribunales?', ['Jdo. L. y G. de Laja', 'Jdo. L. y G. de Mulchén', 'Jdo. de Familia de Tomé'], [1, 1, 1]], ['2', '¿Qué hojas y modalidades?', ['Espera', 'Cumplimiento', 'Informes', 'RES', 'AMB', 'FAE', 'DCE', 'Residencia'], [1, 1, 1, 1, 1, 1, 1, 1]]].map(([n, q, ops, on]) => `
        <div class="fila" style="align-items:flex-start;padding:8px 0;${n === '2' ? 'border-top:1px solid var(--border)' : ''}"><span class="mono" style="width:26px;height:26px;border-radius:50%;display:grid;place-items:center;background:var(--accent);color:#fff;font-size:11px;flex:none">${ico('visto', 's14')}</span>
          <div style="flex:1"><b style="font-weight:600">${q}</b><div class="fila" style="flex-wrap:wrap;gap:6px;margin-top:7px">${ops.map((o, i) => `<span class="btn sm" style="${on[i] ? 'background:var(--accent-soft);border-color:color-mix(in srgb,var(--accent) 40%,transparent);color:var(--accent-ink)' : ''}">${on[i] ? ico('visto', 's14 c-acc') : ''}${o}</span>`).join('')}</div></div></div>`).join('')}
        <div class="fila" style="align-items:flex-start;padding:10px 0 2px;border-top:1px solid var(--border)"><span class="mono" style="width:26px;height:26px;border-radius:50%;display:grid;place-items:center;background:var(--hilo);color:#fff;font-size:11px;flex:none;box-shadow:0 0 0 4px var(--hilo-soft)">3</span>
          <div style="flex:1"><div class="fila" style="justify-content:space-between"><b style="font-weight:600">¿Cuántas pestañas de Chrome?</b><span class="seg"><span>1</span><span>2</span><span>3</span><span class="on">4</span><span>5</span><span>6</span></span></div>
          <p class="c-mut" style="font-size:12.5px;margin:4px 0 10px">Con 4 pestañas: hasta <b class="mono" style="color:var(--text)">4</b> lecturas simultáneas por pestaña en bitácoras, <b class="mono" style="color:var(--text)">16</b> en total (límite global 16). Más pestañas no cargan más a SITFA.</p>
          <div style="display:grid;grid-template-columns:repeat(3,1fr);gap:8px">${[['Conexión 1 de 4', 'principal', 82], ['Conexión 2 de 4', 'lectura', 64], ['Conexión 3 de 4', 'lectura', 58], ['Conexión 4 de 4', 'historias', 40], ['Conexión 5', 'libre', -1], ['Conexión 6', 'libre', -1]].map(([t, r, p]) => `<div style="border:1px ${p < 0 ? 'dashed' : 'solid'} var(--border-strong);border-radius:10px;padding:8px 9px;${p < 0 ? 'opacity:.6' : 'background:var(--card)'}">
            <div class="fila" style="gap:6px;font-size:12px;font-weight:600">${ico('conexion', 's14 ' + (p < 0 ? 'c-mut' : 'c-acc'))}${t}</div><div class="lbl" style="font-size:11px;margin:2px 0 6px">${r}</div>
            <div style="height:4px;border-radius:2px;background:var(--subtle);overflow:hidden">${p > 0 ? `<i style="display:block;height:100%;width:${p}%;background:var(--accent)"></i>` : ''}</div></div>`).join('')}</div></div></div>
      </div>
      <div class="panel" style="padding:12px 18px;display:grid;grid-template-columns:repeat(2,1fr);gap:8px 24px">
        ${[['Informes por vencer (60 días)', 1], ['Un paquete por hoja', 0], ['Incluir historia de causas · 2 simultáneas, reintento a 90 s', 1], ['Solo documentos Lite', 0]].map(([t, on]) => `<span class="fila" style="gap:9px;font-size:13px"><span class="check ${on ? 'on' : ''}"></span>${t}</span>`).join('')}
      </div>
      <div class="sig calma"><span class="ic">${ico('historia', 's20')}</span><span class="txt"><b>Descargando:</b> 11 de 18 consultas · bitácoras 9/12 · historias 2/6 <small>Si se corta, «Retomar paquete…» sigue desde la consulta 12 sin repetir lo hecho.</small></span><span class="btn sm">${ico('recargar', 's14')}Retomar paquete…</span></div>
    </div>
    <div class="panel" style="padding:16px 18px;display:flex;flex-direction:column;gap:10px">
      <span class="h2">${ico('paquete', 's20')}Lo que vas a obtener</span>
      <div style="display:grid;place-items:center;padding:2px 0">${ILUS.paquete(230)}</div>
      <div class="fila" style="align-items:baseline;gap:8px"><span class="mono" style="font-size:30px;font-weight:600;line-height:1">18</span><span class="c-mut">consultas · 3 tribunales · 8 hojas</span></div>
      <pre class="mono" style="font-size:11.5px;line-height:1.6;background:var(--subtle);border:1px solid var(--border);border-radius:10px;padding:10px 12px;color:var(--muted)"><span style="color:var(--text)">Captura_CSMP_2026-12-17/</span>
├─ consolidado.xlsx
├─ Espera.xlsx · Cumplimiento.xlsx
├─ bitacoras/ <span class="c-acc">ULTIMA_OBS_CENTRO</span>
├─ historia/  <span class="c-mut">6 causas</span>
└─ flujo.json <span class="c-mut">motivo · pestaña</span></pre>
      <span class="btn pri" style="justify-content:center">${ico('descargar', 's16')}Consultar y crear paquete CSMP</span>
      <div class="fila" style="gap:8px"><span class="btn sm" style="flex:1;justify-content:center">${ico('residencia', 's14')}Abrir en Residencia</span><span class="btn sm" style="flex:1;justify-content:center">${ico('meta4', 's14')}Abrir en Meta 4</span></div>
      <div style="border-top:1px solid var(--border);padding-top:10px;margin-top:2px"><div class="lbl" style="margin-bottom:4px">Paquetes anteriores</div>${[['Captura_CSMP_2026-12-10', '18 consultas · 0 fallidas'], ['Captura_CSMP_2026-12-03', '17 consultas · 1 reintentada']].map(([a, b]) => `<div class="fila" style="font-size:12px;padding:4px 0">${ico('paquete', 's14 c-mut')}<span class="mono" style="flex:1;font-size:11px">${a}</span><span class="c-mut">${b}</span></div>`).join('')}<span class="btn sm ghost" style="padding:0;margin-top:4px">${ico('recargar', 's14')}Re-empaquetar desde respaldo… (sin conectar a SITFA)</span></div>
    </div>
  </div>`, { estados: { ...PEND_DIA, descargador: ['', '11 de 18', 'alerta'] }, lleno: 0 });

PANTALLAS.residencia = () => app('residencia', '<span class="paso">Informe del mes</span><b>Residencia</b><span>/</span><span>2 · Revisar</span>', `<span class="btn pri">Continuar a 3 · Exportar ${ico('siguiente', 's16')}</span>`, '', `
  <div class="cab"><div class="t"><h1>Informe de Residencia <em>· diciembre</em></h1><p>Corte propuesto <b class="mono" style="color:var(--text)">30-11-2026</b>: la captura cayó al inicio del mes siguiente. Puedes cambiarlo.</p></div>
    <div class="fila" style="gap:6px">${[['1', 'Importar', 'hecha'], ['2', 'Revisar', 'actual'], ['3', 'Exportar', '']].map(([n, t, s], i) => `${i ? '<span style="width:28px;border-top:2px dashed var(--hilo)"></span>' : ''}<span class="fila" style="gap:7px;font-weight:600;${s ? '' : 'color:var(--muted)'}"><span style="width:24px;height:24px;border-radius:50%;display:grid;place-items:center;font:600 11px var(--f-mono);${s === 'hecha' ? 'background:var(--accent);color:#fff' : s === 'actual' ? 'background:var(--hilo);color:#fff' : 'border:1.5px solid var(--border-strong)'}">${s === 'hecha' ? ico('visto', 's14') : n}</span>${n} · ${t}</span>`).join('')}</div></div>
  <div class="panel" style="padding:12px 16px;display:grid;grid-template-columns:96px repeat(4,1fr);gap:18px;align-items:center">
    ${ILUS.residencia(96)}
    ${[['Bitácoras', 100, '42 verificadas · 0 fallidas', ''], ['Histórico protección', 100, '42 verificadas', ''], ['Calendarios', 95, '40 verificadas · 2 parciales', 'amb'], ['Historia de causa', 80, '1 sin lectura (opcional)', 'mut']].map(([t, p, s, c]) => `<div><div class="fila" style="justify-content:space-between"><b style="font-weight:600;font-size:13px">${t}</b><span class="num ${c === 'amb' ? 'c-amb' : ''}">${p}%</span></div><div style="height:6px;border-radius:3px;background:var(--subtle);margin:6px 0 4px;overflow:hidden"><i style="display:block;height:100%;width:${p}%;background:${c === 'amb' ? 'var(--amber)' : c === 'mut' ? 'var(--gray)' : 'var(--accent)'}"></i></div><span class="lbl" style="font-size:11.5px">${s}</span></div>`).join('')}
  </div>
  <div class="grid" style="grid-template-columns:1fr 330px;flex:1">
    <div class="panel" style="padding:12px 0 0;overflow:hidden;display:flex;flex-direction:column">
      <div class="tabs" style="padding:0 16px">${[['duplicado', 'Duplicados', '1 grupos · 2 filas'], ['excel', 'Filas del informe', '42', 1], ['migrante', 'Migrantes', '2'], ['bitacora', 'Órdenes', '3'], ['visto', 'Brecha final', '7/9']].map(([i, t, n, on]) => `<span class="${on ? 'on' : ''}">${ico(i, 's14')}${t} <span class="mono c-mut">${n}</span></span>`).join('')}</div>
      <div class="fila" style="padding:10px 16px"><span class="seg"><span class="on">Ingresados <span class="mono">31</span></span><span>Espera <span class="mono">8</span></span><span>Egresados <span class="mono">3</span></span></span><span class="lbl" style="margin-left:auto">Columna L concordada en femenino cuando corresponde</span></div>
      <table>${cols(['100px', '170px', '48px', '120px', '52px', 'auto', '200px'])}<thead><tr><th>RIT</th><th>NNA</th><th>Sexo</th><th>Col. L · condición</th><th>Col. Y</th><th>Programa</th><th>Aviso</th></tr></thead><tbody>
      ${[['P-204-2099', 'Camila Ejemplo Uno', 'F', 'Ingresada', '—', 'Residencia Ficticia Sur', '<span class="tag amb">Migrante candidato</span>'], ['X-311-2099', 'Mateo Ejemplo Dos', 'M', 'Ingresado', '—', 'Residencia Ficticia Norte', '<span class="tag">Duplicado de RUT</span>'], ['P-118-2099', 'Valentina Ejemplo Tres', 'F', 'Derivada', '—', 'Residencia Ficticia Costa', '<span class="c-mut">—</span>'], ['X-402-2099', 'Lucas Ejemplo Cuatro', 'M', 'Ingresado', '—', 'Residencia Ficticia Sur', '<span class="tag acc">OB vigente</span>'], ['P-215-2099', 'Antonia Ejemplo Cinco', 'F', 'Ingresada', '—', 'Residencia Ficticia Centro', '<span class="c-mut">—</span>'], ['X-520-2099', 'Julieta Ejemplo Seis', 'F', 'Egresada', '—', 'Residencia Ficticia Norte', '<span class="c-mut">—</span>'], ['P-233-2099', 'Gaspar Ejemplo Siete', 'M', 'Ingresado', '—', 'Residencia Ficticia Costa', '<span class="tag red">Sin lectura calendario</span>'], ['X-610-2099', 'Florencia Ejemplo Ocho', 'F', 'Ingresada', '—', 'Residencia Ficticia Sur', '<span class="c-mut">—</span>']].map(r => `<tr><td class="mono" style="font-size:12px;width:110px">${r[0]}</td><td style="width:190px">${r[1]}</td><td class="mono" style="width:56px">${r[2]}</td><td style="width:150px">${r[2] === 'F' ? `<b style="font-weight:600" class="c-acc">${r[3]}</b>` : r[3]}</td><td class="c-mut" style="width:60px">${r[4]}</td><td style="width:200px">${r[5]}</td><td>${r[6]}</td></tr>`).join('')}
      </tbody></table>
    </div>
    <div style="display:flex;flex-direction:column;gap:12px;min-height:0">
      <div class="panel" style="padding:12px 14px">
        <span class="h2">${ico('migrante', 's20')}Candidatos a Migrantes</span>
        <p class="lbl" style="margin:4px 0 8px">Confirma o descarta antes de exportar. Nada se agrega solo.</p>
        ${[['Camila Ejemplo Uno', 'Nacionalidad: VENEZOLANA en columna F'], ['Tomás Ejemplo Nueve', 'Nacionalidad: COLOMBIANA en ficha']].map(([n, m]) => `<div style="border-top:1px solid var(--border);padding:8px 0"><b style="font-weight:600;font-size:13px">${n}</b><div class="lbl" style="font-size:11.5px">${m}</div><div class="fila" style="gap:6px;margin-top:6px"><span class="btn sm">${ico('visto', 's14')}Confirmar</span><span class="btn sm ghost" style="color:var(--muted)">Descartar</span></div></div>`).join('')}
      </div>
      <div class="panel" style="padding:12px 14px;flex:1">
        <div class="fila" style="justify-content:space-between"><span class="h2">${ico('visto', 's20')}Brecha final</span><span class="mono c-amb" style="font-size:12px">7 de 9</span></div>
        <div style="margin-top:8px;display:grid;gap:5px;font-size:12.5px">${['Fechas de ingreso completas', 'Columna L concordada', 'Columna Y en ESPERA', 'Sin RUT duplicado sin revisar', 'Egresos con fecha', 'Programas en catálogo', 'Órdenes vigentes cruzadas', 'Migrantes confirmados', 'Calendarios con lectura'].map((t, i) => `<span class="fila" style="gap:8px"><span class="mono c-mut" style="font-size:10.5px;width:52px">R-BF-0${i + 1}</span>${i < 7 ? ico('visto', 's14 c-acc') : `<i class="punto amber"></i>`}<span style="${i < 7 ? '' : 'color:var(--amber);font-weight:500'}">${t}</span></span>`).join('')}</div>
      </div>
    </div>
  </div>`, { resid: 'paso 2/3' });

PANTALLAS.correos = () => app('correos', paso(3, 'Comunicar') + '<span>/</span><span>Correos · Espera</span>', `<span class="btn pri">${ico('carpeta', 's16')}Guardar 6 en Borradores<span style="opacity:.8;font-weight:400">· no se envía</span></span>`, '', `
  <div class="cab"><div class="t"><h1>Correos <em>· 6 borradores</em></h1><p>Flow los deja en Borradores de Outlook (o como .eml sin enviar). Tú revisas y envías.</p></div></div>
  <div class="sig"><span class="ic">${ico('alerta', 's20')}</span><span class="txt"><b>2 de 6 borradores no tienen a quién enviarse.</b> <small>Elige un contacto sugerido o escribe la dirección; Flow la recuerda para la próxima vez.</small></span><span class="btn sm">Completar ahora ${ico('siguiente', 's14')}</span></div>
  <div class="panel fila" style="padding:9px 14px;gap:18px;white-space:nowrap">
    <span class="fila" style="gap:8px"><span class="lbl">Saludo del lote</span><span class="seg"><span>Mantener plantilla</span><span>Buenos días:</span><span>Buenas tardes:</span><span class="on">Estimados:</span></span></span>
    
    <span class="fila" style="gap:10px;margin-left:auto"><span class="lbl">Guardar en</span><span class="fila" style="gap:6px"><span class="radio on"></span>Borradores de Outlook</span><span class="fila" style="gap:6px"><span class="radio"></span>Archivos .eml</span></span>
  </div>
  <div class="grid" style="grid-template-columns:330px 1fr;flex:1">
    <div class="panel" style="padding:6px;display:flex;flex-direction:column;gap:2px;overflow:hidden">
      ${[['PRM Ficticio Laja', 'Jdo. L. y G. de Laja', '2 filas', 'sin', 1], ['RFA Ficticia Sur', 'Jdo. L. y G. de Laja', '1 fila', 'ok'], ['DCE Ficticio Biobío', 'Jdo. L. y G. de Mulchén', '2 filas', 'ok'], ['FAE Ficticio Costa', 'Jdo. de Familia de Tomé', '1 fila', 'sin'], ['Espera · informativo al tribunal', 'Jdo. L. y G. de Laja', '3 filas', 'ok'], ['Espera · informativo al tribunal', 'Jdo. L. y G. de Mulchén', '2 filas', 'guard']].map(([t, s, f, st, on]) => `
      <div class="fila" style="align-items:flex-start;padding:10px 10px;border-radius:10px;${on ? 'background:var(--accent-soft);box-shadow:inset 3px 0 0 var(--accent)' : ''}"><span class="check on" style="margin-top:2px"></span><span style="flex:1;min-width:0"><b style="font-weight:600;font-size:13px;display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${t}</b><span class="lbl" style="font-size:11.5px">${s} · ${f}</span></span>
      ${st === 'sin' ? `<span class="tag amb">¿A quién va?</span>` : st === 'guard' ? `<span class="tag acc">guardado</span>` : `<span class="c-acc">${ico('usuario', 's14')}</span>`}</div>`).join('')}
    </div>
    <div class="panel" style="padding:14px 16px;display:flex;flex-direction:column;gap:9px">
      <div class="fila"><span class="lbl" style="width:56px">Para</span><span class="campo" style="flex:1;border-color:var(--amber);box-shadow:0 0 0 3px var(--amber-soft);color:var(--muted)">¿A quién va? Escribe o elige un contacto</span></div>
      <div class="fila" style="padding-left:66px;gap:6px"><span class="lbl" style="font-size:11.5px">Sugeridos de Contactos:</span><span class="btn sm">${ico('usuario', 's14')}coordinacion@prm-laja.ejemplo.cl</span><span class="btn sm">${ico('usuario', 's14')}direccion@prm-laja.ejemplo.cl</span></div>
      <div class="fila"><span class="lbl" style="width:56px">CC</span><span class="campo ro" style="flex:1">${ico('candado', 's16 c-acc')}<span class="mono">ucc_concepcion@pjud.cl</span><span class="lbl" style="margin-left:auto;font-size:11.5px">fijo · no se puede quitar</span></span></div>
      <div class="fila"><span class="lbl" style="width:56px">Asunto</span><span class="campo" style="flex:1">Lista de espera — PRM Ficticio Laja — Jdo. L. y G. de Laja</span></div>
      <div style="border:1px solid var(--border-strong);border-radius:10px;padding:12px 14px;line-height:1.6;flex:1;background:var(--card)"><b style="font-weight:600;background:var(--hilo-soft);padding:0 3px;border-radius:3px">Estimados:</b><br><br>Junto con saludar, se acompaña nómina de registros en lista de espera de PRM Ficticio Laja, correspondientes al Juzgado de Letras y Garantía de Laja. Se solicita informar la fecha estimada de ingreso efectivo y el estado de las gestiones realizadas.<br><br>Atentamente,</div>
      <div class="fila" style="justify-content:space-between"><span class="h2" style="font-size:13px">${ico('adjunto', 's16')}Nómina adjunta <span class="lbl">· desmarca lo que no va</span></span><span class="mono c-mut" style="font-size:11px">Nomina_PRM_Ficticio_Laja.xlsx</span></div>
      <div class="lbl" style="font-size:11.5px;margin-top:-4px">El saludo del lote cambia solo la primera línea; tus ediciones manuales se respetan.</div><table style="border:1px solid var(--border)">${cols(['36px', '110px', 'auto', '200px', '70px'])}<tbody>${[['P-103-2099', 'Agustina Ejemplo Siete', 'PRM Ficticio Laja', 78], ['P-106-2099', 'Josefa Ejemplo Trece', 'PRM Ficticio Laja', 66]].map(r => `<tr><td style="width:28px"><span class="check on"></span></td><td class="mono" style="font-size:12px;width:110px">${r[0]}</td><td>${r[1]}</td><td>${r[2]}</td><td class="r num c-red" style="width:70px">${r[3]} d</td></tr>`).join('')}</tbody></table>
      <div class="fila" style="justify-content:flex-end;gap:8px"><span class="btn sm">${ico('adjunto', 's14')}Guardar solo la nómina</span><span class="btn sm pri">${ico('carpeta', 's14')}Guardar este borrador</span></div>
    </div>
  </div>`, { estados: { ...PEND_DIA, trabajo: ['hecha', '15 visadas', 'ok'] }, lleno: 88 });

PANTALLAS.resoluciones = () => app('resoluciones', paso(4, 'Resolver') + '<span>/</span><span>Resoluciones</span>', `<span class="btn pri">${ico('documento', 's16')}Generar 3 proyectos Word</span>`, '', `
  <div class="cab"><div class="t"><h1>Resoluciones <em>· 3 proyectos</em></h1><p>Proyectos .docx para revisión del tribunal. Flow no firma ni tramita.</p></div></div>
  <div class="panel fila" style="padding:9px 14px;gap:14px">
    <span class="lbl">Fecha de los proyectos</span><span class="campo" style="width:150px">${ico('calendario', 's16 c-mut')}<span class="mono">22-12-2026</span></span><span class="btn sm">Aplicar a todos</span>
    <span class="fila" style="gap:6px;font-size:12.5px" class="c-acc">${ico('visto', 's14 c-acc')}<span class="c-acc">0 variables pendientes</span> <span class="lbl">· ningún {{…}} sin llenar</span></span>
    <span class="fila" style="gap:8px;margin-left:auto"><span class="lbl">Matrices</span><span class="tag">Laja</span><span class="tag">Mulchén</span><span class="tag">Tomé</span></span>
  </div>
  <div class="grid" style="grid-template-columns:270px 330px 1fr;flex:1">
    <div class="panel" style="padding:6px;display:flex;flex-direction:column;gap:2px">
      ${[['PC_IE', 'P-101-2099', 'Benjamín Ejemplo Cuatro', 'Laja · RFA Ficticia Sur', 1], ['NOMENCL', 'X-101-2099', 'Valentina Ejemplo Tres', 'Tomé · FAE Ficticio Costa'], ['PC_INFO', 'P-103-2099', 'Agustina Ejemplo Siete', 'Laja · PRM Ficticio Laja']].map(([t, r, n, s, on]) => `<div style="padding:10px;border-radius:10px;${on ? 'background:var(--accent-soft);box-shadow:inset 3px 0 0 var(--accent)' : ''}"><div class="fila" style="justify-content:space-between"><span class="tag ${on ? 'acc' : ''}">${t}</span><span class="mono c-mut" style="font-size:11px">${r}</span></div><b style="font-weight:600;display:block;margin-top:5px">${n}</b><span class="lbl" style="font-size:11.5px">${s}</span></div>`).join('')}
      <div class="lbl" style="font-size:11.5px;padding:10px;margin-top:auto;border-top:1px solid var(--border)">Si un RIT tiene dos nomenclaturas distintas, Flow divide el proyecto (D09).</div>
    </div>
    <div class="panel" style="padding:14px 16px;display:flex;flex-direction:column;gap:12px">
      <div><span class="lbl">Tipo de proyecto</span><div style="margin-top:6px"><span class="seg"><span class="on">PC_IE</span><span>PC_INFO</span><span>NOMENCL</span></span></div><span class="lbl" style="font-size:11.5px;display:block;margin-top:5px">Cambiar el tipo conserva la fecha masiva y las filas hermanas.</span></div>
      <div><span class="lbl">Nomenclatura</span><div style="display:grid;gap:5px;margin-top:6px">${['Ingreso Efectivo', 'Ingreso Informe de Cumplimiento X', 'Egreso de servicio protección especializada y otras redes', 'Ingreso de servicio protección especializada y otras redes'].map((t, i) => `<span class="fila" style="gap:8px;font-size:12.5px;padding:6px 8px;border-radius:8px;border:1px solid ${i === 0 ? 'color-mix(in srgb,var(--accent) 40%,transparent)' : 'var(--border)'};${i === 0 ? 'background:var(--accent-soft)' : ''}"><span class="radio ${i === 0 ? 'on' : ''}"></span>${t}</span>`).join('')}<span class="campo" style="color:var(--muted);font-size:12.5px">${ico('editar', 's14')}Otra (texto libre)…</span></div>
      <span class="lbl" style="font-size:11.5px">Origen: evento del motor <span class="mono">P_FINALIZADA</span></span></div>
      <div style="border-radius:10px;padding:10px 12px;background:var(--accent-soft);border:1px solid color-mix(in srgb,var(--accent) 30%,transparent);font-size:12.5px;line-height:1.5"><div class="fila" style="gap:6px;font-weight:600;margin-bottom:4px;color:var(--accent-ink)">${ico('revisar', 's14')}Observación de la fila en Trabajo</div>Benjamín RFA: supera 30 días en espera; ingreso efectivo informado el 09-12-2026. Se propone tener presente el ingreso.</div>
      <div class="fila" style="gap:10px"><span class="lbl">Plazo</span><span class="campo mono" style="width:120px">12 meses</span><span class="lbl" style="font-size:11.5px">normalizado desde «12 Meses (1 año)»</span></div>
    </div>
    <div class="panel" style="padding:16px;background:var(--subtle);display:flex;flex-direction:column;gap:8px;overflow:hidden">
      <div class="fila" style="justify-content:space-between"><span class="lbl">Vista previa · idéntica al .docx</span><span class="mono c-mut" style="font-size:11px">Laja_PC_IE_P-101-2099.docx</span></div>
      <div style="background:#FFFFFF;color:#1B1D1A;border:1px solid var(--border);border-radius:4px;padding:26px 30px;font:14px/1.7 'Newsreader','Fraunces',Georgia,serif;box-shadow:var(--shadow);flex:1">
        <div style="text-align:right;font-size:13px">Laja, veintidós de diciembre de dos mil veintiséis.</div><br>
        <b>VISTO:</b><br>Atendido el mérito de los antecedentes que obran en autos y de conformidad a lo dispuesto en los artículos 15 y 16 de la Ley N° 19.968, se resuelve:<br><br>
        Advirtiendo el Tribunal el tiempo de espera transcurrido, ofíciese al programa <b>RFA Ficticia Sur</b> a fin de que informe la fecha del ingreso efectivo de <b>Benjamín Ejemplo Cuatro, cédula de identidad N° 11.333.333-3</b>, medida vigente por un plazo de 12 meses.<br><br>
        — Notifíquese vía correo electrónico al programa interventor y cúmplase.<br>— Sirva la presente resolución de suficiente y atento oficio remisor.<br><br><span class="mono" style="font-size:12px">RIT: P-101-2099</span>
      </div>
    </div>
  </div>`, { estados: { ...PEND_DIA, trabajo: ['hecha', '15 visadas', 'ok'], correos: ['hecha', '6 guardados', 'ok'] }, lleno: 132 });

PANTALLAS.meta4 = () => app('meta4', '<span class="paso">Informe del mes</span><b>Meta 4</b><span>/</span><span>diciembre 2026</span>', `<span class="btn pri">${ico('excel', 's16')}Generar Meta 4 (.xlsx)</span>`, '', `
  <div class="cab"><div class="t"><h1>Meta 4 <em>· cruce mensual por tribunal</em></h1><p>Usa los lotes que dejó el Descargador. El alcance acreditado del lote y el período de observaciones se leen por separado.</p></div>
    <span class="btn">${ico('mas', 's16')}Agregar lote…</span></div>
  <div class="grid" style="grid-template-columns:1fr 1fr">
    <div class="panel" style="padding:14px 18px"><div class="fila" style="justify-content:space-between"><span class="h2">${ico('paquete', 's20')}Alcance acreditado del lote</span><span class="tag acc">acreditado</span></div>
      <div class="fila" style="gap:28px;margin-top:10px">${[['Lotes', '2'], ['Tribunales', '3'], ['Desde', '01-12-2026'], ['Hasta', '17-12-2026']].map(([l, v]) => `<div><div class="lbl">${l}</div><div class="mono" style="font-size:19px;font-weight:600">${v}</div></div>`).join('')}</div></div>
    <div class="panel" style="padding:14px 18px"><div class="fila" style="justify-content:space-between"><span class="h2">${ico('calendario', 's20')}Período de observaciones</span><span class="tag">editable</span></div>
      <div class="fila" style="gap:28px;margin-top:10px">${[['Desde', '01-12-2026'], ['Hasta', '31-12-2026'], ['Cobertura', '96 %'], ['Sin lectura', '2']].map(([l, v], i) => `<div><div class="lbl">${l}</div><div class="mono ${i === 3 ? 'c-amb' : ''}" style="font-size:19px;font-weight:600">${v}</div></div>`).join('')}</div></div>
  </div>
  <div class="grid" style="grid-template-columns:1fr 360px;flex:1">
    <div class="panel" style="overflow:hidden"><table>${cols(['auto', '70px', '130px', '70px', '100px', '170px', '56px'])}<thead><tr><th>Tribunal</th><th class="r">Causas</th><th class="r">Con obs. en período</th><th class="r">Sin obs.</th><th class="r">Bitácoras OK</th><th>Cobertura</th><th class="r">Meta</th></tr></thead><tbody>
      ${[['Jdo. L. y G. de Laja', 64, 61, 3, 64, 95], ['Jdo. L. y G. de Mulchén', 48, 47, 1, 46, 98], ['Jdo. de Familia de Tomé', 71, 66, 5, 70, 93], ['Total', 183, 174, 9, 180, 95]].map((r, i) => `<tr style="${i === 3 ? 'font-weight:600' : ''}"><td><span class="fila" style="gap:8px">${ico('tribunal', 's16 c-mut')}${r[0]}</span></td><td class="r num">${r[1]}</td><td class="r num">${r[2]}</td><td class="r num ${r[3] > 3 ? 'c-amb' : ''}">${r[3]}</td><td class="r num">${r[4]}</td><td><span class="fila" style="gap:8px"><span style="flex:1;height:6px;border-radius:3px;background:var(--subtle);overflow:hidden"><i style="display:block;height:100%;width:${r[5]}%;background:var(--accent)"></i></span><span class="num">${r[5]}%</span></span></td><td class="r">${r[5] >= 95 ? ico('visto', 's14 c-acc') : `<span class="c-amb">${ico('alerta', 's14')}</span>`}</td></tr>`).join('')}
    </tbody></table>
    <div class="lbl" style="padding:12px 16px;font-size:12px">Meta: 95 % de causas con observación en el período. Tomé queda bajo la meta por 5 causas sin observación: revísalas en Revisar · Cumplimiento.</div>
    <div style="padding:0 16px 14px"><div class="lbl" style="margin-bottom:6px">Sin observación en el período · Tomé</div>${[['X-701-2099', 'Rafael Ejemplo Uno', 'FAE Ficticio Costa', '41 d'], ['X-702-2099', 'Elisa Ejemplo Dos', 'PIE Ficticio Norte', '37 d'], ['P-703-2099', 'Ignacio Ejemplo Tres', 'PRM Ficticio Tomé', '33 d'], ['X-704-2099', 'Paula Ejemplo Cuatro', 'DCE Ficticio Biobío', '32 d'], ['P-705-2099', 'Simón Ejemplo Cinco', 'FAE Ficticio Costa', '31 d']].map(r => `<div class="fila" style="padding:6px 0;border-top:1px solid var(--border);font-size:12.5px"><span class="mono" style="width:96px;font-size:11.5px">${r[0]}</span><span style="width:190px">${r[1]}</span><span class="c-mut" style="flex:1">${r[2]}</span><span class="num c-amb">${r[3]} sin obs.</span></div>`).join('')}</div></div>
    <div class="panel" style="padding:14px 16px;display:flex;flex-direction:column;gap:10px">
      <span class="h2">${ico('grafico', 's20')}Observaciones por semana</span>
      <svg viewBox="0 0 320 150" style="width:100%">${[[38, 52], [58, 70], [44, 61], [20, 30]].map(([a, b], i) => `<rect x="${24 + i * 76}" y="${130 - a * 1.6}" width="24" height="${a * 1.6}" rx="3" fill="var(--accent)"/><rect x="${52 + i * 76}" y="${130 - b * 1.6}" width="24" height="${b * 1.6}" rx="3" fill="color-mix(in srgb,var(--accent) 35%,var(--card))"/><text x="${50 + i * 76}" y="146" text-anchor="middle" font-family="JetBrains Mono" font-size="10" fill="var(--muted)">sem ${i + 1}</text>`).join('')}<line x1="10" y1="130" x2="314" y2="130" stroke="var(--border-strong)"/></svg>
      <div class="fila" style="gap:14px;font-size:12px" class="lbl"><span class="fila" style="gap:6px"><i style="width:10px;height:10px;border-radius:2px;background:var(--accent)"></i>con bitácora</span><span class="fila" style="gap:6px"><i style="width:10px;height:10px;border-radius:2px;background:color-mix(in srgb,var(--accent) 35%,var(--card))"></i>total</span></div>
      <div><div class="lbl" style="margin-bottom:4px">Lotes agregados</div>${[['Captura_CSMP_2026-12-10', '01–10 dic'], ['Captura_CSMP_2026-12-17', '11–17 dic']].map(([a, b]) => `<div class="fila" style="font-size:12px;padding:5px 0;border-top:1px solid var(--border)">${ico('paquete', 's14 c-acc')}<span class="mono" style="flex:1;font-size:11px">${a}</span><span class="c-mut num" style="font-size:11px">${b}</span></div>`).join('')}</div>
      <div class="sig calma" style="margin-top:auto"><span class="ic">${ico('visto', 's20')}</span><span class="txt"><b>Listo para generar.</b><small>Si el botón se apaga, aquí verás el motivo: falta un lote, falta alcance o hay una tarea en curso.</small></span></div>
    </div>
  </div>`, { meta4: 'listo' });

PANTALLAS.cierre = () => {
  const todo = { descargador: ['hecha', '18 consultas', 'ok'], trabajo: ['hecha', '15 visadas', 'ok'], correos: ['hecha', '6 guardados', 'ok'], resoluciones: ['hecha', '3 Word', 'ok'], cierre: ['hecha', 'cerrada', 'ok'] };
  return app('cierre', paso(5, 'Cerrar') + '<span>/</span><span>Resultados</span>', `<span class="btn">${ico('carpeta', 's16')}Abrir carpeta de productos</span>`, '', `
  <div class="panel" style="padding:16px 26px;display:grid;grid-template-columns:210px 1fr;gap:26px;align-items:center">
    ${ILUS.cierre(210)}
    <div><div class="eyebrow">${ico('hilo', 's14')}jornada cerrada · miércoles 17 de diciembre · 17:58</div>
      <h1 style="font:600 34px/1.1 var(--f-display);letter-spacing:-.015em">Buen cierre. Todo quedó en su lugar.</h1>
      <p style="font-size:15.5px;color:var(--muted);margin-top:8px;max-width:640px">Visaste <b style="color:var(--text)">15 observaciones</b>, dejaste <b style="color:var(--text)">6 borradores</b> en Outlook y generaste <b style="color:var(--text)">3 proyectos de resolución</b>. Nada se envió ni se escribió en RUS: eso lo decides tú.</p>
      <div class="fila" style="gap:34px;margin-top:16px">${[['15', 'visadas'], ['6', 'borradores guardados'], ['3', 'proyectos Word'], ['1', 'Excel de observaciones']].map(([n, t]) => `<div><div class="mono" style="font-size:28px;font-weight:600;line-height:1">${n}</div><div class="lbl">${t}</div></div>`).join('')}</div></div>
  </div>
  <div class="grid" style="grid-template-columns:1fr 1fr 1fr">
    <div class="panel" style="padding:14px 18px;display:flex;flex-direction:column;gap:10px"><span class="h2">${ico('escudo', 's20')}Garantías de hoy</span>
      ${[['CC en 6 de 6 borradores', 'medido: cada borrador guardado lleva ucc_concepcion@pjud.cl', 'visto'], ['0 correos enviados', 'Flow no tiene cómo enviar: solo guarda borradores', 'candado'], ['0 escrituras en RUS o SATURNO', 'Flow solo lee; el texto lo copias tú', 'candado']].map(([t, s, i]) => `<div class="fila" style="align-items:flex-start;gap:10px;border-top:1px solid var(--border);padding-top:9px"><span class="c-acc" style="margin-top:1px">${ico(i, 's16')}</span><span><b style="font-weight:600">${t}</b><span class="lbl" style="display:block;font-size:11.5px">${s}</span></span></div>`).join('')}</div>
    <div class="panel" style="padding:14px 18px;display:flex;flex-direction:column;gap:10px"><span class="h2">${ico('calendario', 's20')}Para mañana</span>
      ${[['Residencia: falta 3 · Exportar', 'corte 30-11 · 7 de 9 en brecha final', 'residencia'], ['Meta 4: corte 31-12', 'Tomé bajo la meta por 5 causas', 'meta4'], ['3 informes vencen en ≤ 60 días', 'Cumplimiento · Laja y Tomé', 'reloj']].map(([t, s, i]) => `<div class="fila" style="align-items:flex-start;gap:10px;border-top:1px solid var(--border);padding-top:9px"><span class="c-amb" style="margin-top:1px">${ico(i, 's16')}</span><span style="flex:1"><b style="font-weight:600">${t}</b><span class="lbl" style="display:block;font-size:11.5px">${s}</span></span>${ico('siguiente', 's14 c-mut')}</div>`).join('')}
      <span class="lbl" style="font-size:11.5px;margin-top:auto">Se guarda en la carpeta de datos local, junto a la sesión.</span></div>
    <div class="panel" style="padding:14px 18px;display:flex;flex-direction:column;gap:8px"><span class="h2">${ico('grafico', 's20')}Causas en espera por tribunal</span>
      <svg viewBox="0 0 320 150" style="width:100%;margin-top:4px">${[['Laja', 6, 2], ['Mulchén', 5, 1], ['Tomé', 4, 3]].map(([t, a, b], i) => `<text x="0" y="${32 + i * 44}" font-family="Instrument Sans" font-size="12" fill="var(--text)">${t}</text><rect x="70" y="${20 + i * 44}" width="${a * 26}" height="16" rx="3" fill="var(--accent)"/><rect x="${72 + a * 26}" y="${20 + i * 44}" width="${b * 26}" height="16" rx="3" fill="var(--red)"/><text x="${80 + (a + b) * 26}" y="${32 + i * 44}" font-family="JetBrains Mono" font-size="11" fill="var(--muted)">${a + b}</text>`).join('')}</svg>
      <div class="fila" style="gap:14px;font-size:12px;color:var(--muted)"><span class="fila" style="gap:6px"><i style="width:10px;height:10px;border-radius:2px;background:var(--accent)"></i>dentro de plazo</span><span class="fila" style="gap:6px"><i style="width:10px;height:10px;border-radius:2px;background:var(--red)"></i>sobre 30 días</span></div>
      <span class="btn sm" style="margin-top:auto;align-self:flex-start">${ico('meta4', 's14')}Llevar a Meta 4</span></div>
  </div>
  <div class="panel" style="flex:1;overflow:hidden"><div class="fila" style="padding:10px 16px;justify-content:space-between"><span class="h2">${ico('carpeta', 's20')}Productos de la sesión</span><span class="mono c-mut" style="font-size:11px">Documents/Flow_Productos/2026-12-17</span></div>
  <table>${cols(['70px', '190px', 'auto', '170px'])}<tbody>${[['17:41', 'excel', 'Excel de observaciones', 'Ejemplo_ficticio_Espera_observaciones_20261217.xlsx'], ['17:36', 'documento', 'Proyectos Word (3)', 'Laja_PC_IE_P-101-2099.docx · +2'], ['17:12', 'comunicar', 'Borradores Outlook (6)', 'Lista de espera — PRM Ficticio Laja · +5'], ['17:12', 'adjunto', 'Nóminas adjuntas (6)', 'Nomina_PRM_Ficticio_Laja.xlsx · +5']].map(r => `<tr><td class="num c-mut">${r[0]}</td><td><span class="fila" style="gap:8px">${ico(r[1], 's16 c-acc')}${r[2]}</span></td><td class="mono" style="font-size:11.5px">${r[3]}</td><td class="r"><span class="btn sm">Abrir</span> <span class="btn sm">${ico('carpeta', 's14')}</span></td></tr>`).join('')}</tbody></table></div>`, { estados: todo, lleno: 176, extra: '' });
};

PANTALLAS.anonimizador = () => app('anonimizador', '<span class="paso">Resguardo</span><b>Anonimizador</b>', `<span class="btn pri">${ico('anonimizador', 's16')}Crear copias anonimizadas</span>`, '', `
  <div class="cab"><div class="t"><h1>Anonimizador <em>· copias locales</em></h1><p>Crea copias con identidades ficticias para capacitar o reportar fallas. Los originales no se tocan y nada sale del equipo.</p></div><span class="tag acc">100 % local · sin red</span></div>
  <div class="grid" style="grid-template-columns:1fr 1fr;flex:1">
    <div style="display:flex;flex-direction:column;gap:12px">
      <div class="panel" style="padding:18px 20px 10px;display:grid;justify-items:center;text-align:center;border-style:dashed;border-width:1.5px;gap:4px">${ico('carpeta', 's28 c-acc')}<b style="font-weight:600">Arrastra archivos o paquetes ZIP aquí</b><span class="lbl">Excel, CSV, HTML, XML, JSON, TXT, Word</span>
        <div style="width:100%;margin-top:8px;text-align:left">${[['excel', 'Ejemplo_ficticio_Espera.xlsx', '18 filas · 4 columnas sensibles'], ['paquete', 'Captura_CSMP_2026-12-17.zip', '6 archivos · bitácoras incluidas'], ['documento', 'Laja_PC_IE_P-101-2099.docx', '1 nombre · 1 RUT']].map(([i, a, b]) => `<div class="fila" style="padding:6px 0;border-top:1px solid var(--border);font-size:12.5px">${ico(i, 's16 c-acc')}<span class="mono" style="flex:1;font-size:11.5px">${a}</span><span class="c-mut">${b}</span></div>`).join('')}</div></div>
      <div class="grid" style="grid-template-columns:1fr 1fr;gap:10px">${[['Estricto', 'Reemplaza nombres, RUT, RIT y menciones en textos libres y bitácoras.', 1], ['Conservador', 'Solo columnas estructuradas; deja intactos los textos de relato.', 0]].map(([t, s, on]) => `<div class="panel" style="padding:12px 14px;${on ? 'border-color:var(--accent);box-shadow:0 0 0 3px var(--accent-soft)' : ''}"><div class="fila" style="gap:8px"><span class="radio ${on ? 'on' : ''}"></span><b style="font-weight:600">${t}</b>${on ? '<span class="tag acc" style="margin-left:auto">recomendado</span>' : ''}</div><p class="lbl" style="margin-top:6px;font-size:12px">${s}</p></div>`).join('')}</div>
      <div class="panel" style="padding:12px 16px;display:grid;grid-template-columns:170px 1fr;gap:10px 14px;align-items:center">
        <span class="lbl">Semilla determinista</span><span class="campo mono">capacitacion-csmp-2026</span>
        <span class="lbl">Desplazar fechas</span><span class="fila" style="gap:8px"><span class="campo mono" style="width:90px">+14 días</span><span class="lbl" style="font-size:11.5px">conserva los intervalos</span></span>
        <span class="lbl">Fechas de nacimiento</span><span class="fila" style="gap:8px"><span class="check on"></span>Normalizar al 1 de enero</span>
        <span class="lbl">Carpeta de salida</span><span class="campo" style="color:var(--muted)">${ico('carpeta', 's16')}junto al original · /anonimizado</span>
      </div>
    </div>
    <div class="panel" style="padding:16px 18px;display:flex;flex-direction:column;gap:12px">
      <div class="fila" style="justify-content:space-between"><span class="h2">${ico('ojo', 's20')}Antes → después, en vivo</span>${ILUS.sello(110)}</div>
      ${[['Nombre', 'Matías Ejemplo Dos', 'Lucas Ficticio Siete'], ['RUT', '11.111.111-1', '24.819.302-K'], ['RIT', 'X-100-2099', 'X-418-2099'], ['Nacimiento', '10-06-2019', '01-01-2019'], ['Tribunal', 'Jdo. L. y G. de Mulchén', 'se conserva'], ['Correo', 'coordinacion@prm-laja.ejemplo.cl', 'contacto07@anon.local'], ['Relato', '«familia citada por Matías…»', '«familia citada por Lucas…»']].map(([k, a, b]) => `<div class="fila" style="border-top:1px solid var(--border);padding-top:10px"><span class="lbl" style="width:96px">${k}</span><span class="mono" style="flex:1;font-size:12.5px;color:var(--muted);text-decoration:line-through;text-decoration-color:var(--border-strong)">${a}</span>${ico('siguiente', 's16 c-mut')}<span class="mono" style="flex:1;font-size:12.5px;color:var(--accent-ink);font-weight:500;padding-left:10px">${b}</span></div>`).join('')}
      <div class="fila" style="gap:22px;border-top:1px solid var(--border);padding-top:10px;font-size:12.5px"><span><b class="mono">42</b> <span class="c-mut">reemplazos</span></span><span><b class="mono">0</b> <span class="c-mut">pendientes</span></span><span><b class="mono">3</b> <span class="c-mut">archivos</span></span><span class="c-mut" style="margin-left:auto">semilla estable: mismas personas ficticias entre ejecuciones</span></div>
      <div class="sig calma" style="margin-top:auto"><span class="ic">${ico('escudo', 's20')}</span><span class="txt"><b>Auditoría previa automática</b><small>Si queda algún RUT o nombre original en la copia, Flow bloquea la salida y te muestra dónde.</small></span></div>
    </div>
  </div>`);

PANTALLAS.paleta = () => app('ajustes', '<span class="paso">Resguardo</span><b>Ajustes</b><span>/</span><span>Reglas y umbrales</span>', `<span class="btn">Restaurar base</span><span class="btn pri">Aplicar a la nómina</span>`, '', `
  <div class="cab"><div class="t"><h1>Ajustes</h1><p>Los textos base y los umbrales vienen de la referencia; lo que cambies se marca y se puede restaurar.</p></div></div>
  <div class="tabs">${[['ajustes', 'Reglas y umbrales', '16', 1], ['usuario', 'Preferencias', ''], ['contactos', 'Contactos', '24'], ['carpeta', 'Carpetas y Descargador', ''], ['recargar', 'Actualizaciones', ''], ['teclado', 'Atajos', '']].map(([i, t, n, on]) => `<span class="${on ? 'on' : ''}">${ico(i, 's14')}${t} ${n ? `<span class="mono c-mut">${n}</span>` : ''}</span>`).join('')}</div>
  <div class="grid" style="grid-template-columns:1fr 1fr;flex:1">
    <div class="panel" style="padding:12px 16px">${[['Plazos de consulta en Espera', [['DCE: consultar ingreso efectivo desde', 0], ['Laja: proyecto PC_IE y correo desde', 30, 1], ['Mulchén: proyecto PC_IE y correo desde', 30], ['Tomé: correo y proyecto PC_IE desde', 60]]], ['Alertas preventivas', [['Avisar mayoría de edad desde', 60], ['Resolución considerada reciente', 30], ['Avisar informe por vencer dentro de', 60]]]].map(([g, its]) => `<div class="lbl" style="margin:8px 0 4px;color:var(--accent-ink);font-weight:600">${g}</div>${its.map(([t, v, ch]) => `<div class="fila" style="justify-content:space-between;padding:7px 0;border-top:1px solid var(--border)"><span>${t}</span><span class="campo mono" style="width:86px;height:30px;justify-content:flex-end;${ch ? 'border-color:var(--red);color:var(--red)' : ''}">${v} d</span></div>`).join('')}`).join('')}</div>
    <div class="panel" style="padding:12px 16px"><span class="h2">${ico('ojo', 's20')}Simulador de regla</span></div>
  </div>`, {
  extra: `<div class="overlay"><div class="panel" style="width:620px;box-shadow:0 30px 80px -20px rgba(0,0,0,.6);overflow:hidden">
    <div class="fila" style="padding:14px 16px;border-bottom:1px solid var(--border);gap:10px">${ico('buscar', 's20 c-acc')}<span style="font-size:16px">resid<span style="border-left:2px solid var(--accent);margin-left:1px"></span></span><span class="kc" style="margin-left:auto">Esc</span></div>
    <div style="padding:8px">
      <div class="lbl" style="padding:6px 10px">Ir a</div>
      ${[['residencia', 'Residencia · Informe mensual', 'paso 2 de 3', 1, 'Enter'], ['meta4', 'Meta 4 · cruce por tribunal', 'corte 31-12', 0, 'Ctrl 6']].map(([i, t, s, on, k]) => `<div class="fila" style="padding:9px 10px;border-radius:8px;${on ? 'background:var(--accent-soft)' : ''}">${ico(i, 's16 ' + (on ? 'c-acc' : 'c-mut'))}<span style="flex:1">${t} <span class="lbl">· ${s}</span></span><span class="kc">${k}</span></div>`).join('')}
      <div class="lbl" style="padding:10px 10px 6px">Acciones</div>
      ${[['carpeta', 'Abrir planilla base de Residencia…', ''], ['paquete', 'Incorporar el paquete del Descargador (17-dic)', ''], ['excel', 'Exportar Informe_Residencia_2026-11-30.xlsx', 'Ctrl E']].map(([i, t, k]) => `<div class="fila" style="padding:9px 10px;border-radius:8px">${ico(i, 's16 c-mut')}<span style="flex:1">${t}</span>${k ? `<span class="kc">${k}</span>` : ''}</div>`).join('')}
      <div class="lbl" style="padding:10px 10px 6px">Casos</div>
      <div class="fila" style="padding:9px 10px;border-radius:8px">${ico('usuario', 's16 c-mut')}<span style="flex:1"><span class="mono" style="font-size:12px">P-204-2099</span> · Camila Ejemplo Uno <span class="lbl">· Residencia Ficticia Sur</span></span></div>
    </div>
    <div class="fila" style="padding:9px 16px;border-top:1px solid var(--border);gap:16px;font-size:11.5px;color:var(--muted)"><span><span class="kc">↑↓</span> moverse</span><span><span class="kc">Enter</span> abrir</span><span><span class="kc">Tab</span> filtrar por tipo</span></div>
  </div></div>` });
