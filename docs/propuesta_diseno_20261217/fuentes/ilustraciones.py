"""Ilustraciones SVG de Flow: expediente cosido (portada), bandeja vacía y jornada cerrada. Usan los íconos de iconos.json."""
import json
from pathlib import Path

D = Path(__file__).parent
IC = json.loads((D / "iconos.json").read_text(encoding="utf-8"))["svg"]

NOCHE, HILO, VIOLETA, PAPEL, TINTA, BORDE = "#1A1530", "#E8B64C", "#5A32C0", "#F3F2F7", "#1D1A2B", "#E3E0EC"
VISADO, PLAZO, LILA = "#0B7A52", "#9A5B00", "#ECE6FB"
FILTRO_TINTA = """<filter id="tinta" x="-10%" y="-10%" width="120%" height="120%"><feTurbulence type="fractalNoise" baseFrequency=".85" numOctaves="2" seed="7"/>
<feColorMatrix values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 -0.9 1.45"/><feComposite in="SourceGraphic" operator="in"/></filter>"""


def ico(nombre, x, y, lado, color, grosor=1.75):
    s = lado / 24
    return (f'<g transform="translate({x} {y}) scale({s})" fill="none" stroke="{color}" stroke-width="{grosor}" '
            f'stroke-linecap="round" stroke-linejoin="round">{IC[nombre]}</g>')


def sello(x, y, rot, texto, sub, color=VIOLETA, ancho=190, clase="sello"):
    return f"""<g class="{clase}" transform="translate({x} {y}) rotate({rot})" filter="url(#tinta)" opacity=".92">
<rect x="{-ancho/2}" y="-38" width="{ancho}" height="76" rx="10" fill="none" stroke="{color}" stroke-width="4"/>
<rect x="{-ancho/2+7}" y="-31" width="{ancho-14}" height="62" rx="6" fill="none" stroke="{color}" stroke-width="1.6"/>
<text x="0" y="6" text-anchor="middle" font-family="Archivo" font-stretch="125%" font-weight="800" font-size="31" letter-spacing="4" fill="{color}">{texto}</text>
<text x="0" y="24" text-anchor="middle" font-family="Archivo" font-weight="600" font-size="11" letter-spacing="3" fill="{color}">{sub}</text></g>"""


def expediente():
    """Cinco fojas con pestañas por estación, cosidas con hilo dorado; timbre VISADO sobre la primera."""
    est = [("descargar", "Descargar"), ("revisar", "Revisar"), ("comunicar", "Comunicar"), ("resolver", "Resolver"), ("informar", "Informar")]
    p = [f'<svg viewBox="0 0 600 460" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Expediente de cinco fojas con pestañas Descargar, Revisar, Comunicar, Resolver e Informar, cosido con hilo dorado y timbrado VISADO."><defs>{FILTRO_TINTA}'
         '<filter id="sombra" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="0" dy="10" stdDeviation="12" flood-color="#000" flood-opacity=".35"/></filter></defs>']
    # pestañas (detrás de las fojas): escalonadas a la derecha
    for i, (k, t) in enumerate(est):
        ty = 52 + i * 66
        hecho = i < 2
        fondo = HILO if i == 1 else ("#FFFFFF" if not hecho else "#FFF6E0")
        p.append(f'<g class="pest" style="--i:{i}"><rect x="404" y="{ty}" width="160" height="50" rx="9" fill="{fondo}" stroke="{BORDE}"/>'
                 + ico(k, 442, ty + 13, 24, NOCHE if i == 1 else VIOLETA)
                 + f'<text x="474" y="{ty + 31}" font-family="Archivo" font-weight="700" font-size="14" fill="{NOCHE}">{t}</text>'
                 + (f'<circle cx="425" cy="{ty + 25}" r="9" fill="{VISADO}"/><path d="M420.5 {ty+25} l3 3 l5.5 -6" stroke="#fff" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>' if i == 0 else
                    f'<text x="425" y="{ty + 30}" text-anchor="middle" font-family="Archivo" font-stretch="125%" font-weight="800" font-size="13" fill="{NOCHE}">{i + 1}</text>')
                 + '</g>')
    # fojas apiladas
    for i in range(4, -1, -1):
        ox, oy = 40 + i * 7, 26 + i * 7
        p.append(f'<rect x="{ox}" y="{oy}" width="330" height="400" rx="6" fill="{"#FFFFFF" if i == 0 else "#F7F5FB"}" stroke="{BORDE}" {"filter=\"url(#sombra)\"" if i == 4 else ""}/>')
    # contenido de la primera foja
    p.append(f'<text x="96" y="72" font-family="Archivo" font-stretch="125%" font-weight="800" font-size="20" fill="{TINTA}">Revisar · Espera</text>')
    p.append(f'<rect x="96" y="86" width="244" height="8" rx="4" fill="{BORDE}"/><rect x="96" y="86" width="40" height="8" rx="4" fill="{VISADO}"/>'
             f'<rect x="138" y="86" width="150" height="8" rx="4" fill="{VIOLETA}"/><rect x="290" y="86" width="26" height="8" rx="4" fill="{PLAZO}"/>')
    filas = [(LILA, VIOLETA), ("#E2F3EC", VISADO), (LILA, VIOLETA), ("#FBF0DC", PLAZO), ("#E2F3EC", VISADO), (LILA, VIOLETA), (LILA, VIOLETA), ("#EEEDF2", "#827E92")]
    for j, (f, c) in enumerate(filas):
        y = 116 + j * 34
        p.append(f'<rect x="96" y="{y}" width="46" height="16" rx="8" fill="{f}"/><rect x="104" y="{y + 6}" width="30" height="4" rx="2" fill="{c}"/>'
                 f'<rect x="154" y="{y + 5}" width="{60 + (j * 23) % 50}" height="6" rx="3" fill="#D8D4E4"/><rect x="{232 + (j * 11) % 20}" y="{y + 5}" width="{48 + (j * 17) % 40}" height="6" rx="3" fill="#E6E3EE"/>')
    # perforaciones y costura
    agujeros = [62 + k * 44 for k in range(8)]
    for y in agujeros:
        p.append(f'<circle cx="66" cy="{y}" r="3.2" fill="{NOCHE}" opacity=".55"/>')
    for k in range(len(agujeros) - 1):
        if k % 2 == 0:
            y0, y1 = agujeros[k] + 4, agujeros[k + 1] - 4
            p.append(f'<line class="punto" style="--k:{k}" x1="66" y1="{y0}" x2="66" y2="{y1}" stroke="{HILO}" stroke-width="4.5" stroke-linecap="round"/>')
    ult = agujeros[-1]
    p.append(f'<path class="cola" d="M66 {ult} C 60 {ult + 40}, 20 {ult + 28}, 30 {ult + 52} S 110 {ult + 70}, 150 {ult + 46}" fill="none" stroke="{HILO}" stroke-width="3.5" stroke-linecap="round" pathLength="1"/>')
    p.append(f'<g class="aguja"><line x1="150" y1="{ult + 46}" x2="214" y2="{ult + 8}" stroke="#C9C4D8" stroke-width="4" stroke-linecap="round"/>'
             f'<ellipse cx="208" cy="{ult + 12}" rx="4.5" ry="2.2" transform="rotate(-31 208 {ult + 12})" fill="none" stroke="{NOCHE}" stroke-width="1.6"/></g>')
    p.append(sello(250, 300, -11, "VISADO", "17 · DIC · 2026"))
    p.append("</svg>")
    return "".join(p)


def bandeja():
    """Bandeja vacía con una foja que entra: pantalla de primer uso."""
    return f"""<svg viewBox="0 0 320 220" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Bandeja vacía con una foja entrando y el hilo dorado esperando.">
<ellipse cx="160" cy="196" rx="128" ry="12" fill="{NOCHE}" opacity=".08"/>
<g class="foja"><rect x="104" y="18" width="112" height="140" rx="6" fill="#fff" stroke="{BORDE}"/>
<rect x="120" y="38" width="70" height="8" rx="4" fill="{VIOLETA}" opacity=".85"/>
{''.join(f'<rect x="120" y="{58 + j * 16}" width="{80 - (j * 13) % 30}" height="6" rx="3" fill="#DCD8E6"/>' for j in range(5))}</g>
<path d="M40 118 L60 178 H260 L280 118" fill="{LILA}" stroke="{VIOLETA}" stroke-width="2.5" stroke-linejoin="round"/>
<path d="M40 118 H104 L116 140 H204 L216 118 H280" fill="none" stroke="{VIOLETA}" stroke-width="2.5" stroke-linejoin="round"/>
<path d="M286 70 C 300 100, 250 104, 262 132 S 300 160, 296 190" fill="none" stroke="{HILO}" stroke-width="3" stroke-linecap="round" stroke-dasharray="9 7"/>
<line x1="270" y1="34" x2="296" y2="68" stroke="#B9B3CB" stroke-width="3.5" stroke-linecap="round"/></svg>"""


def cerrado():
    """Expediente cerrado y atado con el hilo: cierre de la jornada."""
    return f"""<svg viewBox="0 0 360 300" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="Carpeta de expediente cerrada, atada con hilo dorado y timbrada Jornada cerrada."><defs>{FILTRO_TINTA}</defs>
<ellipse cx="180" cy="272" rx="140" ry="12" fill="#000" opacity=".25"/>
<rect x="58" y="48" width="244" height="214" rx="8" fill="#F7F5FB" stroke="{BORDE}"/>
<rect x="50" y="40" width="244" height="214" rx="8" fill="#fff" stroke="{BORDE}"/>
<path d="M50 70 H120 L134 56 H294" fill="none" stroke="{BORDE}" stroke-width="2"/>
<rect x="232" y="40" width="10" height="214" fill="{HILO}"/>
<rect x="50" y="146" width="244" height="10" fill="{HILO}"/>
<path d="M237 151 C 206 106, 186 136, 237 151 C 286 106, 296 136, 237 151" fill="none" stroke="{HILO}" stroke-width="7" stroke-linecap="round"/>
<path d="M237 151 C 228 186, 222 200, 214 222 M237 151 C 250 186, 262 196, 276 218" fill="none" stroke="{HILO}" stroke-width="6" stroke-linecap="round"/>
<circle cx="237" cy="151" r="9" fill="{HILO}" stroke="#C99A33" stroke-width="2"/>
<text x="76" y="104" font-family="Archivo" font-stretch="125%" font-weight="800" font-size="17" fill="{TINTA}">Espera · 17-12</text>
<rect x="76" y="116" width="92" height="7" rx="3.5" fill="#DCD8E6"/>
{sello(126, 214, -9, "CERRADA", "17 · 12 · 2026", VISADO, 168, "sello2").replace('font-size="31"', 'font-size="22"').replace('letter-spacing="4"', 'letter-spacing="2"')}
</svg>"""


if __name__ == "__main__":
    for n, f in [("expediente", expediente), ("bandeja", bandeja), ("cerrado", cerrado)]:
        (D / f"{n}.svg").write_text(f(), encoding="utf-8")
    print("ok")
