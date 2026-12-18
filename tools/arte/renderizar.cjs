// Rasteriza las ilustraciones «Cuaderno» (tools/arte/ilustraciones.js) a PNG 2x, una variante por tema,
// en app/recursos/arte/. Las incrusta arte.rs con include_bytes!. Uso: node tools/arte/renderizar.cjs
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');
const raiz = path.resolve(__dirname, '../..');
const js = fs.readFileSync(path.join(__dirname, 'ilustraciones.js'), 'utf8');
const TEMAS = {
  claro: '--text:#1B1D1A;--card:#FFFEFB;--subtle:#F3F0E9;--border-strong:#D3CCBF;--accent:#006B4F;--accent-soft:#E5F0EB;--accent-ink:#00513C;--hilo:#A9781E;--hilo-soft:#F4E9D3',
  oscuro: '--text:#ECEEE9;--card:#1A1E1B;--subtle:#161A17;--border-strong:#3A423D;--accent:#45C29A;--accent-soft:#173129;--accent-ink:#7FDBBD;--hilo:#E2B45E;--hilo-soft:#2E2716',
};
const ARTE = { portada: 300, paquete: 220, residencia: 180, cierre: 210, sello: 170 };
(async () => {
  const b = await chromium.launch();
  for (const [tema, vars] of Object.entries(TEMAS)) {
    for (const [k, w] of Object.entries(ARTE)) {
      // Página nueva en cada vuelta: setContent reutiliza la ventana y las const del script chocarían.
      const p = await b.newPage({ deviceScaleFactor: 2 });
      await p.setContent(`<html><body style="margin:0;background:transparent;${vars}"><div id="a" style="display:inline-block"></div><script>${js}; document.getElementById('a').innerHTML = ILUS['${k}'](${w});</script></body></html>`);
      const el = await p.$('#a svg');
      const destino = path.join(raiz, 'app/recursos/arte', `${k}_${tema}.png`);
      await el.screenshot({ path: destino, omitBackground: true });
      console.log(path.relative(raiz, destino));
      await p.close();
    }
  }
  await b.close();
})();
