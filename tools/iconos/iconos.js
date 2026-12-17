// Set «Cuaderno»: grilla 24, trazo 1.6, relleno duotono 16 %. Solo líneas, arcos y rectángulos redondeados:
// cada figura se traduce 1:1 a egui::Painter (line_segment, circle_stroke, rect_stroke, add(PathShape)).
const ICONOS = {
  inicio: '<path class="duo" d="M4 11 12 4l8 7v9H4z"/><path d="M3 11.5 12 4l9 7.5"/><path d="M5.5 10v10h13V10"/><path d="M10 20v-5.5h4V20"/>',
  descargar: '<rect class="duo" x="3" y="13" width="18" height="7" rx="2"/><path d="M12 3.5v10"/><path d="m7.5 9.5 4.5 4.5 4.5-4.5"/><path d="M3 13v5a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-5"/><path d="M3 13h4.5l1.5 2.5h6l1.5-2.5H21"/>',
  revisar: '<rect class="duo" x="4" y="3.5" width="16" height="17" rx="2.5"/><rect x="4" y="3.5" width="16" height="17" rx="2.5"/><path d="m7.5 9 1.5 1.5 3-3"/><path d="M14 9h3"/><path d="m7.5 15.5 1.5 1.5 3-3"/><path d="M14 15.5h3"/>',
  comunicar: '<rect class="duo" x="3" y="5.5" width="18" height="13" rx="2.5"/><rect x="3" y="5.5" width="18" height="13" rx="2.5"/><path d="m4 7.5 8 6 8-6"/>',
  resolver: '<path class="duo" d="M3.5 13.5h6l-3-6zM14.5 13.5h6l-3-6z"/><path d="M12 4v16"/><path d="M8 20h8"/><path d="M5 6.5h14"/><path d="M12 4.2v2.3"/><path d="m6.5 7.5-3 6h6z"/><path d="m17.5 7.5-3 6h6z"/>',
  cerrar: '<path class="duo" d="M5 4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3z"/><path d="M5 17V4h11a3 3 0 0 1 3 3v13H8a3 3 0 0 1-3-3 3 3 0 0 1 3-3h11"/><path d="m9 9.5 2 2 4-4"/>',
  meta4: '<rect class="duo" x="3.5" y="5" width="17" height="15" rx="2.5"/><rect x="3.5" y="5" width="17" height="15" rx="2.5"/><path d="M3.5 10h17"/><path d="M8 3v4M16 3v4"/><path d="M7.5 13.5h2M11 13.5h2M14.5 13.5h2M7.5 16.5h2M11 16.5h2"/>',
  residencia: '<path class="duo" d="M5 10.5 12 5l7 5.5V20H5z"/><path d="M3 12 12 4.5 21 12"/><path d="M5.5 10.5V20h13v-9.5"/><path d="M12 13.2c-1-.9-2.6-.3-2.6 1 0 1.5 2.6 3 2.6 3s2.6-1.5 2.6-3c0-1.3-1.6-1.9-2.6-1z"/>',
  anonimizador: '<path class="duo" d="M12 3.5 19 6v5.5c0 4.5-3 7.6-7 9-4-1.4-7-4.5-7-9V6z"/><path d="M12 3.5 19 6v5.5c0 4.5-3 7.6-7 9-4-1.4-7-4.5-7-9V6z"/><path d="M8.5 11.5c1-.9 2-.9 3 0M12.5 11.5c1-.9 2-.9 3 0"/><path d="M9.5 15.5h5"/>',
  contactos: '<circle class="duo" cx="9" cy="8.5" r="3.5"/><circle cx="9" cy="8.5" r="3.5"/><path d="M3 19.5c.6-3.2 3-5 6-5s5.4 1.8 6 5"/><path d="M15.5 5.3a3.3 3.3 0 0 1 0 6.4"/><path d="M17.5 14.8c1.9.6 3.1 2.3 3.5 4.7"/>',
  ajustes: '<path d="M4 6.5h9M17 6.5h3M4 12h3M11 12h9M4 17.5h11M19 17.5h1"/><circle class="duo" cx="15" cy="6.5" r="2"/><circle cx="15" cy="6.5" r="2"/><circle class="duo" cx="9" cy="12" r="2"/><circle cx="9" cy="12" r="2"/><circle class="duo" cx="17" cy="17.5" r="2"/><circle cx="17" cy="17.5" r="2"/>',
  buscar: '<circle class="duo" cx="10.5" cy="10.5" r="6"/><circle cx="10.5" cy="10.5" r="6"/><path d="m15 15 5 5"/>',
  escudo: '<path class="duo" d="M12 3.5 19 6v5.5c0 4.5-3 7.6-7 9-4-1.4-7-4.5-7-9V6z"/><path d="M12 3.5 19 6v5.5c0 4.5-3 7.6-7 9-4-1.4-7-4.5-7-9V6z"/><path d="m8.8 12 2.2 2.2 4.2-4.4"/>',
  candado: '<rect class="duo" x="5" y="10.5" width="14" height="10" rx="2.5"/><rect x="5" y="10.5" width="14" height="10" rx="2.5"/><path d="M8 10.5V8a4 4 0 0 1 8 0v2.5"/><path d="M12 14.5v2.5"/>',
  visto: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  alerta: '<path class="duo" d="M12 4 21 19.5H3z"/><path d="M10.3 5.2a2 2 0 0 1 3.4 0l7 12.2a2 2 0 0 1-1.7 3H5a2 2 0 0 1-1.7-3z"/><path d="M12 10v4"/><path d="M12 17.2v.1"/>',
  reloj: '<circle class="duo" cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  carpeta: '<path class="duo" d="M3 7.5a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M3 7.5a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  documento: '<path class="duo" d="M6 3.5h8l4.5 4.5v12.5H6z"/><path d="M14 3.5H7.5a1.5 1.5 0 0 0-1.5 1.5v14a1.5 1.5 0 0 0 1.5 1.5h9.5a1.5 1.5 0 0 0 1.5-1.5V8z"/><path d="M14 3.5V8h4.5"/><path d="M9 12.5h6M9 16h4"/>',
  excel: '<rect class="duo" x="3.5" y="4" width="17" height="16" rx="2.5"/><rect x="3.5" y="4" width="17" height="16" rx="2.5"/><path d="M3.5 9.5h17M3.5 15h17M9.5 9.5V20"/>',
  adjunto: '<path d="M19.5 11.5 12 19a5 5 0 0 1-7-7l8-8a3.3 3.3 0 0 1 4.7 4.7l-7.8 7.8a1.7 1.7 0 0 1-2.4-2.4L14.5 7"/>',
  paquete: '<path class="duo" d="M12 3.5 20 7.5v9l-8 4-8-4v-9z"/><path d="M12 3.5 20 7.5v9l-8 4-8-4v-9z"/><path d="m4 7.5 8 4 8-4"/><path d="M12 11.5v9"/><path d="m8 5.5 8 4"/>',
  conexion: '<rect class="duo" x="3" y="4.5" width="18" height="13" rx="2.5"/><rect x="3" y="4.5" width="18" height="13" rx="2.5"/><path d="M3 8.5h18"/><path d="M6 6.5h.1M8.5 6.5h.1"/><path d="M9 20.5h6M12 17.5v3"/>',
  hilo: '<path d="M4 20c3-3 4.5-6 4.5-9.5S10.5 4 13.5 4 18 6 18 8.5 16 13 13 13s-4 2.5-2 5 6 1.5 9-1"/><circle class="duo" cx="13.5" cy="8.5" r="2"/>',
  siguiente: '<path d="M4 12h15"/><path d="m13.5 6.5 5.5 5.5-5.5 5.5"/>',
  copiar: '<rect class="duo" x="8.5" y="8.5" width="12" height="12" rx="2.5"/><rect x="8.5" y="8.5" width="12" height="12" rx="2.5"/><path d="M15.5 8.5V5.5a2 2 0 0 0-2-2h-8a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h3"/>',
  recargar: '<path d="M20 11.5A8 8 0 0 0 5.6 7"/><path d="M4 4v3.5h3.5"/><path d="M4 12.5A8 8 0 0 0 18.4 17"/><path d="M20 20v-3.5h-3.5"/>',
  luna: '<path class="duo" d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z"/><path d="M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z"/>',
  sol: '<circle class="duo" cx="12" cy="12" r="4"/><circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
  filtro: '<path class="duo" d="M4 5h16l-6 7.5V19l-4-2v-4.5z"/><path d="M4 5h16l-6 7.5V19l-4-2v-4.5z"/>',
  tribunal: '<path class="duo" d="M4 9.5h16L12 4z"/><path d="M3.5 9.5 12 4l8.5 5.5z"/><path d="M6 12v5.5M10 12v5.5M14 12v5.5M18 12v5.5"/><path d="M4 20h16"/>',
  historia: '<path d="M7 4v16"/><circle class="duo" cx="7" cy="7" r="2.2"/><circle cx="7" cy="7" r="2.2"/><circle cx="7" cy="16.5" r="2.2"/><path d="M12 7h8M12 10h5M12 16.5h8M12 19.5h4"/>',
  ojo: '<path class="duo" d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>',
  sello: '<path class="duo" d="M5 16h14v4H5z"/><path d="M9.5 12.5V9.8a2.5 2.5 0 1 1 5 0v2.7"/><path d="M6.5 12.5h11a1.5 1.5 0 0 1 1.5 1.5v2H5v-2a1.5 1.5 0 0 1 1.5-1.5z"/><path d="M5 20h14"/>',
  bitacora: '<path class="duo" d="M6 3.5h12v17H6z"/><rect x="5.5" y="3.5" width="13" height="17" rx="2"/><path d="M9 8h6M9 11.5h6M9 15h3.5"/><path d="M3.5 7h2M3.5 12h2M3.5 17h2"/>',
  calendario: '<rect class="duo" x="3.5" y="5" width="17" height="15" rx="2.5"/><rect x="3.5" y="5" width="17" height="15" rx="2.5"/><path d="M3.5 10h17M8 3v4M16 3v4"/><circle cx="12" cy="15" r="1.2"/>',
  usuario: '<circle class="duo" cx="12" cy="8.5" r="4"/><circle cx="12" cy="8.5" r="4"/><path d="M4.5 20.5c.8-3.8 3.7-6 7.5-6s6.7 2.2 7.5 6"/>',
  migrante: '<circle class="duo" cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17"/><path d="M12 3.5c2.6 2.4 3.8 5.2 3.8 8.5s-1.2 6.1-3.8 8.5c-2.6-2.4-3.8-5.2-3.8-8.5S9.4 5.9 12 3.5z"/>',
  duplicado: '<rect class="duo" x="3.5" y="3.5" width="11" height="11" rx="2.5"/><rect x="3.5" y="3.5" width="11" height="11" rx="2.5"/><rect x="9.5" y="9.5" width="11" height="11" rx="2.5"/>',
  teclado: '<rect class="duo" x="2.5" y="6" width="19" height="12" rx="2.5"/><rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6 9.5h.1M9 9.5h.1M12 9.5h.1M15 9.5h.1M18 9.5h.1M7.5 14.5h9"/>',
  mas: '<path d="M12 5v14M5 12h14"/>',
  editar: '<path class="duo" d="m14.5 5.5 4 4L9 19H5v-4z"/><path d="m14.5 5.5 4 4L9 19H5v-4z"/><path d="m12.5 7.5 4 4"/>',
  grafico: '<path d="M4 4v16h16"/><rect class="duo" x="7" y="11" width="3" height="6" rx=".8"/><rect x="7" y="11" width="3" height="6" rx=".8"/><rect x="12" y="7" width="3" height="10" rx=".8"/><rect x="17" y="13" width="2.5" height="4" rx=".8"/>',
  pestanas: '<path class="duo" d="M3 8h18v12H3z"/><path d="M3 20V6.5A1.5 1.5 0 0 1 4.5 5H9l1.5 3H21v10.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5"/><path d="M10.5 8H3"/><path d="M13 5h4l1.3 3"/>',
  quitar: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>',
  info: '<circle class="duo" cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="8.5"/><path d="M12 11v5.5"/><path d="M12 7.8v.1"/>',
  guardar: '<rect class="duo" x="4" y="4" width="16" height="16" rx="2.5"/><path d="M4 6.5A2.5 2.5 0 0 1 6.5 4h9.5l4 4v9.5a2.5 2.5 0 0 1-2.5 2.5h-11A2.5 2.5 0 0 1 4 17.5z"/><path d="M8 4v4.5h7V4"/><path d="M8 20v-6h8v6"/>',
  deshacer: '<path d="M9 6.5 4.5 11 9 15.5"/><path d="M4.5 11H15a4.5 4.5 0 0 1 0 9h-3"/>',
  basura: '<path class="duo" d="M6.5 7h11l-1 12.5a1.5 1.5 0 0 1-1.5 1.5H9a1.5 1.5 0 0 1-1.5-1.5z"/><path d="M4.5 7h15"/><path d="M9.5 7V4.5h5V7"/><path d="M6.5 7l1 12.5A1.5 1.5 0 0 0 9 21h6a1.5 1.5 0 0 0 1.5-1.5l1-12.5"/><path d="M10.5 11v6M13.5 11v6"/>',
  abrir: '<path class="duo" d="M3.5 19.5 6 11h15l-2.5 8.5z"/><path d="M3.5 19.5V6A1.5 1.5 0 0 1 5 4.5h4.5l2 2.5H18A1.5 1.5 0 0 1 19.5 8.5V11"/><path d="M3.5 19.5 6 11h15l-2.5 8.5z"/>',
};
function ico(n, cls = '') {
  const d = ICONOS[n];
  if (!d) throw new Error('ícono desconocido: ' + n);
  return `<svg class="ico ${cls}" viewBox="0 0 24 24" aria-hidden="true">${d}</svg>`;
}
function dp2(size = 34) {
  return `<svg class="dp2" width="${size}" height="${size}" viewBox="0 0 128 128" aria-label="Flow"><rect x="4" y="4" width="120" height="120" rx="26" fill="#006B4F"/><path d="M38 28h50v16H56v14h28v15H56v27H38z" fill="#fff"/><path d="M70 92c6-9 11-9 16-3s10 6 15-3" fill="none" stroke="#fff" stroke-width="7" stroke-linecap="round"/></svg>`;
}
