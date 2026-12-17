#!/usr/bin/env python3
"""Genera app/src/iconos_datos.rs desde el set «Cuaderno» (docs/rediseno_cuaderno/prototipo/iconos.js).

Cada ícono SVG (grilla 24, trazo 1,6, relleno duotono al 16 %) se aplana a polilíneas para egui::Painter:
- los trazos quedan como polilíneas abiertas o cerradas;
- los rellenos `class="duo"` quedan como triángulos (recorte de orejas), porque egui solo rellena polígonos convexos.

Uso: python3 tools/iconos/iconos.py [ruta/iconos.js] [ruta/iconos_datos.rs]
Solo biblioteca estándar.
"""
import math
import re
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
ENTRADA = RAIZ / "tools/iconos/iconos.js"
SALIDA = RAIZ / "app/src/iconos_datos.rs"
SEG_CURVA = 8
SEG_CIRCULO = 28
SEG_ESQUINA = 5


def numeros(s):
    return [float(x) for x in re.findall(r"-?(?:\d+\.\d*|\.\d+|\d+)(?:e-?\d+)?", s)]


def tokens_path(d):
    for cmd, args in re.findall(r"([MmLlHhVvCcSsQqTtAaZz])([^MmLlHhVvCcSsQqTtAaZz]*)", d):
        yield cmd, args


def args_arco(s):
    """Los flags de arco pueden venir pegados («0 011.5 2»): se leen de a uno."""
    out, i = [], 0
    patron = re.compile(r"\s*,?\s*(-?(?:\d+\.\d*|\.\d+|\d+)(?:e-?\d+)?)")
    while i < len(s):
        k = len(out) % 7
        if k in (3, 4):
            m = re.compile(r"\s*,?\s*([01])").match(s, i)
        else:
            m = patron.match(s, i)
        if not m:
            if s[i:].strip(" ,") == "":
                break
            raise ValueError(f"arco ilegible: {s!r}")
        out.append(float(m.group(1)))
        i = m.end()
    return out


def bezier3(p0, p1, p2, p3, n=SEG_CURVA):
    pts = []
    for k in range(1, n + 1):
        t = k / n
        a = (1 - t) ** 3
        b = 3 * (1 - t) ** 2 * t
        c = 3 * (1 - t) * t ** 2
        e = t ** 3
        pts.append((a * p0[0] + b * p1[0] + c * p2[0] + e * p3[0], a * p0[1] + b * p1[1] + c * p2[1] + e * p3[1]))
    return pts


def arco(p0, rx, ry, rot, grande, horario, p1):
    """Arco elíptico SVG (parametrización por extremos → centro), devuelto como puntos sin el inicial."""
    if rx == 0 or ry == 0:
        return [p1]
    phi = math.radians(rot)
    cphi, sphi = math.cos(phi), math.sin(phi)
    dx, dy = (p0[0] - p1[0]) / 2, (p0[1] - p1[1]) / 2
    x1 = cphi * dx + sphi * dy
    y1 = -sphi * dx + cphi * dy
    rx, ry = abs(rx), abs(ry)
    lam = x1 ** 2 / rx ** 2 + y1 ** 2 / ry ** 2
    if lam > 1:
        rx *= math.sqrt(lam)
        ry *= math.sqrt(lam)
    num = rx ** 2 * ry ** 2 - rx ** 2 * y1 ** 2 - ry ** 2 * x1 ** 2
    den = rx ** 2 * y1 ** 2 + ry ** 2 * x1 ** 2
    co = math.sqrt(max(0.0, num / den)) if den else 0.0
    if grande == horario:
        co = -co
    cx1 = co * rx * y1 / ry
    cy1 = -co * ry * x1 / rx
    cx = cphi * cx1 - sphi * cy1 + (p0[0] + p1[0]) / 2
    cy = sphi * cx1 + cphi * cy1 + (p0[1] + p1[1]) / 2

    def ang(ux, uy, vx, vy):
        a = math.atan2(ux * vy - uy * vx, ux * vx + uy * vy)
        return a

    t1 = ang(1, 0, (x1 - cx1) / rx, (y1 - cy1) / ry)
    dt = ang((x1 - cx1) / rx, (y1 - cy1) / ry, (-x1 - cx1) / rx, (-y1 - cy1) / ry)
    if not horario and dt > 0:
        dt -= 2 * math.pi
    elif horario and dt < 0:
        dt += 2 * math.pi
    n = max(2, int(math.ceil(abs(dt) / (math.pi / 8))))
    pts = []
    for k in range(1, n + 1):
        t = t1 + dt * k / n
        x = rx * math.cos(t)
        y = ry * math.sin(t)
        pts.append((cphi * x - sphi * y + cx, sphi * x + cphi * y + cy))
    pts[-1] = p1
    return pts


def path_a_subtrazos(d):
    """Devuelve [(puntos, cerrado)] de un atributo d."""
    subs, cur, cerrado = [], [], False
    x = y = 0.0
    inicio = (0.0, 0.0)
    ctrl_prev = None
    ult_cmd = ""

    def cortar():
        nonlocal cur, cerrado
        if len(cur) > 1:
            subs.append((cur, cerrado))
        cur, cerrado = [], False

    for cmd, sargs in tokens_path(d):
        rel = cmd.islower()
        C = cmd.upper()
        if C == "Z":
            if cur:
                cerrado = True
                x, y = inicio
            cortar()
            ctrl_prev = None
            ult_cmd = C
            continue
        a = args_arco(sargs) if C == "A" else numeros(sargs)
        paso = {"M": 2, "L": 2, "H": 1, "V": 1, "C": 6, "S": 4, "Q": 4, "T": 2, "A": 7}[C]
        if len(a) % paso:
            raise ValueError(f"argumentos de {cmd}: {sargs!r}")
        for i in range(0, len(a), paso):
            g = a[i:i + paso]
            ox, oy = (x, y) if rel else (0.0, 0.0)
            if C == "M":
                if i == 0:
                    cortar()
                    x, y = ox + g[0], oy + g[1]
                    inicio = (x, y)
                    cur = [(x, y)]
                else:  # pares siguientes de M son L implícitas
                    x, y = ox + g[0], oy + g[1]
                    cur.append((x, y))
                ctrl_prev = None
            elif C == "L":
                x, y = ox + g[0], oy + g[1]
                cur.append((x, y))
                ctrl_prev = None
            elif C == "H":
                x = (x if rel else 0.0) + g[0]
                cur.append((x, y))
                ctrl_prev = None
            elif C == "V":
                y = (y if rel else 0.0) + g[0]
                cur.append((x, y))
                ctrl_prev = None
            elif C == "C":
                p1 = (ox + g[0], oy + g[1])
                p2 = (ox + g[2], oy + g[3])
                p3 = (ox + g[4], oy + g[5])
                cur.extend(bezier3((x, y), p1, p2, p3))
                ctrl_prev = p2
                x, y = p3
            elif C == "S":
                if ctrl_prev is not None and ult_cmd in ("C", "S"):
                    p1 = (2 * x - ctrl_prev[0], 2 * y - ctrl_prev[1])
                else:
                    p1 = (x, y)
                p2 = (ox + g[0], oy + g[1])
                p3 = (ox + g[2], oy + g[3])
                cur.extend(bezier3((x, y), p1, p2, p3))
                ctrl_prev = p2
                x, y = p3
            elif C == "Q":
                q = (ox + g[0], oy + g[1])
                p3 = (ox + g[2], oy + g[3])
                p1 = (x + 2 / 3 * (q[0] - x), y + 2 / 3 * (q[1] - y))
                p2 = (p3[0] + 2 / 3 * (q[0] - p3[0]), p3[1] + 2 / 3 * (q[1] - p3[1]))
                cur.extend(bezier3((x, y), p1, p2, p3))
                ctrl_prev = q
                x, y = p3
            elif C == "A":
                p1 = (ox + g[5], oy + g[6])
                cur.extend(arco((x, y), g[0], g[1], g[2], int(g[3]), int(g[4]), p1))
                x, y = p1
                ctrl_prev = None
            else:
                raise ValueError(f"comando no soportado: {cmd}")
            ult_cmd = C
    cortar()
    return subs


def rect(x, y, w, h, rx, ry):
    rx = min(rx or ry or 0.0, w / 2)
    ry = min(ry or rx or 0.0, h / 2)
    if rx <= 0:
        return [((x, y), (x + w, y), (x + w, y + h), (x, y + h)), True]
    pts = []
    esquinas = [(x + w - rx, y + ry, -90), (x + w - rx, y + h - ry, 0), (x + rx, y + h - ry, 90), (x + rx, y + ry, 180)]
    for cx, cy, a0 in esquinas:
        for k in range(SEG_ESQUINA + 1):
            a = math.radians(a0 + 90 * k / SEG_ESQUINA)
            pts.append((cx + rx * math.cos(a), cy + ry * math.sin(a)))
    return [pts, True]


def circulo(cx, cy, r):
    return [[(cx + r * math.cos(2 * math.pi * k / SEG_CIRCULO), cy + r * math.sin(2 * math.pi * k / SEG_CIRCULO)) for k in range(SEG_CIRCULO)], True]


def limpiar(pts, cerrado):
    out = []
    for p in pts:
        if not out or math.dist(out[-1], p) > 1e-4:
            out.append(p)
    if cerrado and len(out) > 2 and math.dist(out[0], out[-1]) < 1e-4:
        out.pop()
    return out


def area(p):
    return sum(p[i][0] * p[(i + 1) % len(p)][1] - p[(i + 1) % len(p)][0] * p[i][1] for i in range(len(p))) / 2


def triangular(poly):
    """Recorte de orejas para un polígono simple. Devuelve triángulos."""
    pts = [p for p in poly]
    if len(pts) < 3:
        return []
    if area(pts) < 0:
        pts.reverse()
    idx = list(range(len(pts)))
    tris = []

    def cruz(a, b, c):
        return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])

    def dentro(p, a, b, c):
        return cruz(a, b, p) >= -1e-9 and cruz(b, c, p) >= -1e-9 and cruz(c, a, p) >= -1e-9

    guardia = 0
    while len(idx) > 3 and guardia < 10000:
        guardia += 1
        hecho = False
        for k in range(len(idx)):
            i0, i1, i2 = idx[k - 1], idx[k], idx[(k + 1) % len(idx)]
            a, b, c = pts[i0], pts[i1], pts[i2]
            if cruz(a, b, c) <= 1e-9:
                continue
            if any(dentro(pts[j], a, b, c) for j in idx if j not in (i0, i1, i2) and pts[j] not in (a, b, c)):
                continue
            tris.append((a, b, c))
            idx.pop(k)
            hecho = True
            break
        if not hecho:  # polígono degenerado: abanico desde el primer punto
            base = pts[idx[0]]
            for k in range(1, len(idx) - 1):
                tris.append((base, pts[idx[k]], pts[idx[k + 1]]))
            return tris
    if len(idx) == 3:
        tris.append(tuple(pts[i] for i in idx))
    return tris


def atributos(tag):
    return dict(re.findall(r'([a-z]+)="([^"]*)"', tag))


def figura(svg):
    trazos, rellenos = [], []
    for tag in re.findall(r"<(?:path|rect|circle)[^>]*/>", svg):
        a = atributos(tag)
        duo = a.get("class") == "duo"
        if tag.startswith("<path"):
            subs = path_a_subtrazos(a["d"])
        elif tag.startswith("<rect"):
            f = lambda k: float(a.get(k, 0) or 0)
            subs = [rect(f("x"), f("y"), f("width"), f("height"), f("rx"), f("ry"))]
        else:
            subs = [circulo(float(a["cx"]), float(a["cy"]), float(a["r"]))]
        for pts, cerrado in subs:
            pts = limpiar(list(pts), cerrado or duo)
            if duo:
                rellenos.extend(triangular(pts))
            elif len(pts) > 1:
                trazos.append((pts, cerrado))
    return trazos, rellenos


def leer_iconos(js):
    return re.findall(r"^\s+([a-z0-9_]+): '([^']*)',?$", js, flags=re.M)


def camel(n):
    return "".join(p.capitalize() for p in n.split("_")).replace("Meta4", "Meta4")


def f(v):
    s = f"{round(v, 3):.3f}".rstrip("0").rstrip(".")
    return s + ".0" if "." not in s else s


def main():
    entrada = Path(sys.argv[1]) if len(sys.argv) > 1 else ENTRADA
    salida = Path(sys.argv[2]) if len(sys.argv) > 2 else SALIDA
    iconos = leer_iconos(entrada.read_text(encoding="utf-8"))
    cab = [
        "// @generated por tools/iconos/iconos.py desde tools/iconos/iconos.js: no editar a mano.",
        "// Set «Cuaderno»: grilla 24, trazo 1,6, relleno duotono al 16 %.",
        "",
        "use super::{Figura, Trazo};",
        "",
        "#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]",
        "pub enum Icono {",
    ] + [f"    {camel(n)}," for n, _ in iconos] + ["}", ""]
    lineas = [f"pub(super) const TODOS: [Icono; {len(iconos)}] = ["]
    lineas += [f"    Icono::{camel(n)}," for n, _ in iconos]
    lineas += ["];", "", "pub(super) fn figura(i: Icono) -> &'static Figura {", "    match i {"]
    lineas += [f"        Icono::{camel(n)} => &{n.upper()}," for n, _ in iconos]
    lineas += ["    }", "}", "", "pub(super) fn nombre(i: Icono) -> &'static str {", "    match i {"]
    lineas += [f'        Icono::{camel(n)} => "{n}",' for n, _ in iconos]
    lineas += ["    }", "}", ""]
    total_tris = 0
    for n, svg in iconos:
        trazos, rellenos = figura(svg)
        total_tris += len(rellenos)
        lineas.append(f"const {n.upper()}: Figura = Figura {{")
        lineas.append("    trazos: &[")
        for pts, cerrado in trazos:
            lineas.append(f"        Trazo {{ cerrado: {'true' if cerrado else 'false'}, puntos: &[{', '.join(f'[{f(x)}, {f(y)}]' for x, y in pts)}] }},")
        lineas.append("    ],")
        planos = [p for t in rellenos for p in t]
        lineas.append(f"    relleno: &[{', '.join(f'[{f(x)}, {f(y)}]' for x, y in planos)}],")
        lineas.append("};")
        lineas.append("")
    texto = "\n".join(cab + lineas).rstrip() + "\n"
    salida.write_text(texto, encoding="utf-8")
    print(f"{len(iconos)} íconos, {total_tris} triángulos de relleno → {salida.relative_to(RAIZ) if salida.is_relative_to(RAIZ) else salida}")


if __name__ == "__main__":
    main()
