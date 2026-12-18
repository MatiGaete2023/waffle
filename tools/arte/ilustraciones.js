// Ilustraciones «objeto de escritorio»: planas, 3 tintas (papel · verde DP2 · hilo dorado) + línea de tinta.
// En egui se exportan a PNG 2x (include_bytes!, image ya es dependencia) o se pintan con Painter.
const T = 'stroke="var(--text)" stroke-opacity=".78" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"';
const ILUS = {
  portada: (w = 420) => `<svg class="ilus" width="${w}" viewBox="0 0 420 260" fill="none">
    <ellipse cx="214" cy="236" rx="176" ry="12" fill="var(--text)" opacity=".07"/>
    <path d="M40 66 206 48v176L40 236z" fill="var(--subtle)" ${T}/>
    <path d="M372 66 206 48v176l166 12z" fill="var(--card)" ${T}/>
    <path d="M52 74 198 58v156L52 224z" fill="var(--card)" stroke="var(--border-strong)" stroke-width="1.5"/>
    <g stroke="var(--border-strong)" stroke-width="2" stroke-linecap="round">
      <path d="M70 96 180 85M70 116 180 105M70 136 150 128M70 156 176 146M70 176 136 170"/>
      <path d="M226 86 340 96M226 106 350 116M226 126 318 133"/>
    </g>
    <path d="M226 150h46a6 6 0 0 1 6 6v18a6 6 0 0 1-6 6h-46a6 6 0 0 1-6-6v-18a6 6 0 0 1 6-6z" fill="var(--accent-soft)" stroke="var(--accent)" stroke-width="2"/>
    <path d="m234 165 7 7 13-13" stroke="var(--accent)" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/>
    <path d="M292 162h52M292 174h34" stroke="var(--border-strong)" stroke-width="2" stroke-linecap="round"/>
    <path d="M206 48v188" ${T}/>
    <path d="M150 40h22v62l-11-9-11 9z" fill="var(--accent)" ${T}/>
    <path d="M206 72c34 4 46 22 40 44-7 26 26 34 56 30 30-4 52 10 62 34" stroke="var(--hilo)" stroke-width="2.4" stroke-dasharray="7 6" stroke-linecap="round"/>
    <circle cx="206" cy="72" r="4" fill="var(--hilo)"/>
    <g transform="rotate(-32 330 70)"><rect x="268" y="62" width="120" height="14" rx="7" fill="var(--text)" opacity=".9"/><path d="M388 62h12l10 7-10 7h-12z" fill="var(--hilo)" ${T}/><rect x="296" y="62" width="6" height="14" fill="var(--hilo)"/></g>
  </svg>`,
  paquete: (w = 240) => `<svg class="ilus" width="${w}" viewBox="0 0 240 170" fill="none">
    <ellipse cx="120" cy="156" rx="92" ry="8" fill="var(--text)" opacity=".07"/>
    <path d="M58 30h70l18 18v72H58z" fill="var(--card)" ${T} transform="rotate(-8 100 80)"/>
    <path d="M80 26h70l18 18v72H80z" fill="var(--card)" ${T} transform="rotate(5 120 70)"/>
    <g stroke="var(--border-strong)" stroke-width="2" stroke-linecap="round" transform="rotate(5 120 70)"><path d="M92 50h44M92 62h56M92 74h36"/></g>
    <path d="M40 78h160v62a8 8 0 0 1-8 8H48a8 8 0 0 1-8-8z" fill="var(--accent)" ${T}/>
    <path d="M40 78 60 62h120l20 16" fill="var(--accent-soft)" ${T}/>
    <path d="M40 78h160" ${T}/>
    <rect x="92" y="96" width="56" height="26" rx="5" fill="var(--card)" ${T}/>
    <path d="M100 109h24" stroke="var(--text)" stroke-opacity=".5" stroke-width="2.4" stroke-linecap="round"/>
    <path d="M148 109c18 0 26 8 34 22" stroke="var(--hilo)" stroke-width="2.4" stroke-dasharray="6 5" stroke-linecap="round"/>
    <circle cx="186" cy="136" r="9" fill="var(--hilo)" ${T}/>
    <text x="186" y="140" font-family="JetBrains Mono" font-size="10" font-weight="600" fill="#fff" text-anchor="middle">zip</text>
  </svg>`,
  residencia: (w = 200) => `<svg class="ilus" width="${w}" viewBox="0 0 200 150" fill="none">
    <ellipse cx="100" cy="138" rx="80" ry="7" fill="var(--text)" opacity=".07"/>
    <path d="M36 70 100 24l64 46v62H36z" fill="var(--card)" ${T}/>
    <path d="M26 76 100 20l74 56" ${T} stroke-width="2.4"/>
    <rect x="84" y="92" width="32" height="40" rx="3" fill="var(--accent)" ${T}/>
    <rect x="50" y="84" width="22" height="20" rx="3" fill="var(--hilo-soft)" ${T}/>
    <rect x="128" y="84" width="22" height="20" rx="3" fill="var(--hilo-soft)" ${T}/>
    <path d="M100 58c-5-5-13-2-13 5 0 8 13 15 13 15s13-7 13-15c0-7-8-10-13-5z" fill="var(--hilo)" ${T}/>
    <path d="M150 34v16" ${T}/><rect x="143" y="28" width="14" height="10" rx="2" fill="var(--subtle)" ${T}/>
  </svg>`,
  cierre: (w = 230) => `<svg class="ilus" width="${w}" viewBox="0 0 230 170" fill="none">
    <ellipse cx="115" cy="156" rx="96" ry="8" fill="var(--text)" opacity=".07"/>
    <path d="M40 40h140a8 8 0 0 1 8 8v96a8 8 0 0 1-8 8H40z" fill="var(--accent)" ${T}/>
    <path d="M40 40h-6a6 6 0 0 0-6 6v100a6 6 0 0 0 6 6h6z" fill="var(--accent-ink)" ${T}/>
    <path d="M52 52v88" stroke="var(--hilo)" stroke-width="2.4" stroke-dasharray="6 6" stroke-linecap="round"/>
    <rect x="76" y="66" width="88" height="34" rx="4" fill="var(--card)" ${T}/>
    <path d="M88 79h52M88 89h32" stroke="var(--border-strong)" stroke-width="2.4" stroke-linecap="round"/>
    <g transform="rotate(-12 160 124)"><rect x="120" y="108" width="78" height="30" rx="6" fill="var(--card)" stroke="var(--hilo)" stroke-width="2.4"/>
    <text x="159" y="128" font-family="JetBrains Mono" font-size="12" font-weight="700" fill="var(--hilo)" text-anchor="middle" letter-spacing="1.5">VISADA</text></g>
    <path d="M150 40V22l9 7 9-7v18" fill="var(--hilo)" ${T}/>
  </svg>`,
  sello: (w = 180) => `<svg class="ilus" width="${w}" viewBox="0 0 180 140" fill="none">
    <ellipse cx="90" cy="128" rx="70" ry="7" fill="var(--text)" opacity=".07"/>
    <rect x="30" y="58" width="120" height="62" rx="6" fill="var(--card)" ${T}/>
    <path d="M44 74h40M44 86h70M44 98h54" stroke="var(--border-strong)" stroke-width="2.4" stroke-linecap="round"/>
    <rect x="98" y="72" width="40" height="12" rx="3" fill="var(--text)" opacity=".85"/>
    <rect x="44" y="104" width="30" height="8" rx="3" fill="var(--text)" opacity=".85"/>
    <path d="M100 22h30v14a6 6 0 0 1-6 6h-18a6 6 0 0 1-6-6z" fill="var(--accent)" ${T}/>
    <rect x="94" y="42" width="42" height="10" rx="3" fill="var(--hilo)" ${T}/>
  </svg>`,
};
