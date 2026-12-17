// Renderiza cada pantalla del prototipo a PNG (1440×900) con Playwright.
// Uso: node renderizar.cjs <escala 1|2> <carpeta_salida> [pantalla...]
const { chromium } = require('playwright');
const path = require('path');

const PANTALLAS = [
  ['inicio', ''], ['trabajo', ''], ['trabajo_oscuro', 'oscuro'], ['descargador', ''], ['residencia', ''],
  ['correos', ''], ['resoluciones', ''], ['meta4', ''], ['cierre', ''], ['anonimizador', ''], ['paleta', 'oscuro'],
];

(async () => {
  const escala = Number(process.argv[2] || 1);
  const salida = path.resolve(process.argv[3] || '.');
  const solo = process.argv.slice(4);
  const proto = path.resolve(__dirname, '../prototipo/index.html');
  const navegador = await chromium.launch();
  const pagina = await navegador.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: escala });
  pagina.on('pageerror', e => console.error('ERROR JS:', e.message));
  for (const [s, t] of PANTALLAS) {
    if (solo.length && !solo.includes(s)) continue;
    await pagina.goto(`file://${proto}?s=${s}${t ? '&t=' + t : ''}`, { waitUntil: 'networkidle' });
    await pagina.waitForSelector('body[data-listo="1"]', { timeout: 15000 });
    await pagina.waitForTimeout(150);
    await pagina.screenshot({ path: path.join(salida, `${s}.png`) });
    console.log('ok', s);
  }
  await navegador.close();
})();
