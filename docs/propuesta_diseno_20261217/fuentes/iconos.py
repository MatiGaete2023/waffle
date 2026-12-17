"""Juego de íconos de Flow: una sola definición (trazos en grilla de 24) que sale a SVG y a Rust para egui.

Primitivas: ("p", [(x, y), ...], cerrado) polilínea · ("c", cx, cy, r) círculo · ("a", cx, cy, r, g0, g1) arco en grados
(0 = derecha, 90 = abajo) · ("r", x, y, w, h, radio) rectángulo redondeado. Todo se convierte en polilíneas.
"""
import json
import math
import sys
from pathlib import Path

ESCUDO = [(12, 3), (19, 5.8), (19, 11.5), (17.6, 15.6), (12, 21), (6.4, 15.6), (5, 11.5), (5, 5.8)]

ICONOS = {
    "descargar": [("p", [(12, 3.5), (12, 14)], False), ("p", [(7.5, 9.8), (12, 14.3), (16.5, 9.8)], False),
                  ("p", [(3.5, 14), (3.5, 18.5), (5.5, 20.5), (18.5, 20.5), (20.5, 18.5), (20.5, 14)], False)],
    "revisar": [("r", 3.5, 2.5, 12, 16, 2), ("p", [(6.5, 7), (12.5, 7)], False), ("p", [(6.5, 10.5), (10, 10.5)], False),
                ("c", 15.5, 15.5, 4), ("p", [(18.4, 18.4), (21, 21)], False)],
    "comunicar": [("r", 2.5, 5.5, 19, 13.5, 2.2), ("p", [(3.2, 6.6), (12, 13.2), (20.8, 6.6)], False)],
    "resolver": [("r", 4.5, 2.5, 15, 19, 2), ("p", [(8, 7.5), (16, 7.5)], False), ("p", [(8, 11), (16, 11)], False),
                 ("p", [(7.8, 16.8), (9.6, 14.6), (11, 17.2), (12.6, 15), (14.2, 16.8), (16.2, 15.6)], False)],
    "informar": [("p", [(3.5, 3.5), (3.5, 20.5), (20.5, 20.5)], False), ("p", [(8.5, 17), (8.5, 12.5)], False),
                 ("p", [(13, 17), (13, 8)], False), ("p", [(17.5, 17), (17.5, 13.5)], False)],
    "meta4": [("r", 3, 4.5, 18, 16.5, 2.2), ("p", [(3, 9.5), (21, 9.5)], False), ("p", [(8, 2.5), (8, 6.5)], False),
              ("p", [(16, 2.5), (16, 6.5)], False), ("p", [(13.6, 12.4), (9.6, 16.6), (15.2, 16.6)], False),
              ("p", [(13.6, 12.4), (13.6, 18.6)], False)],
    "contactos": [("c", 9, 8.5, 3.4), ("a", 9, 20.5, 6, 180, 360), ("c", 16.8, 8.2, 2.6), ("a", 16.8, 18.2, 4.4, 235, 360)],
    "anonimizador": [("p", ESCUDO, True), ("p", [(8.6, 11.5), (15.4, 11.5)], False), ("p", [(9.8, 14.5), (14.2, 14.5)], False)],
    "ajustes": [("p", [(3.5, 7), (20.5, 7)], False), ("c", 9, 7, 2.2), ("p", [(3.5, 12), (20.5, 12)], False),
                ("c", 15.5, 12, 2.2), ("p", [(3.5, 17), (20.5, 17)], False), ("c", 7, 17, 2.2)],
    "criterio": [("p", [(12, 4), (12, 19.5)], False), ("p", [(8, 20), (16, 20)], False), ("p", [(4.5, 6.5), (19.5, 6.5)], False),
                 ("p", [(4.5, 6.5), (2.3, 12.3)], False), ("p", [(4.5, 6.5), (6.7, 12.3)], False), ("a", 4.5, 12.3, 2.3, 0, 180),
                 ("p", [(2.2, 12.3), (6.8, 12.3)], False),
                 ("p", [(19.5, 6.5), (17.3, 12.3)], False), ("p", [(19.5, 6.5), (21.7, 12.3)], False), ("a", 19.5, 12.3, 2.3, 0, 180),
                 ("p", [(17.2, 12.3), (21.8, 12.3)], False)],
    "visado": [("c", 12, 5, 2.4), ("p", [(10.4, 7.2), (10.4, 11)], False), ("p", [(13.6, 7.2), (13.6, 11)], False),
               ("r", 4.5, 11, 15, 4.5, 1.4), ("p", [(4.5, 19.5), (19.5, 19.5)], False)],
    "excluido": [("c", 12, 12, 8.3), ("p", [(6.2, 17.8), (17.8, 6.2)], False)],
    "candado": [("r", 5, 10.5, 14, 10.5, 2.2), ("p", [(8, 10.5), (8, 7.5)], False), ("a", 12, 7.5, 4, 180, 360),
                ("p", [(16, 7.5), (16, 10.5)], False), ("p", [(12, 14.5), (12, 17)], False)],
    "bitacora": [("r", 4.5, 2.5, 15, 19, 2), ("p", [(8, 2.5), (8, 21.5)], False), ("p", [(11, 7.5), (16.5, 7.5)], False),
                 ("p", [(11, 11), (16.5, 11)], False)],
    "conexion": [("p", [(9, 2.5), (9, 6.5)], False), ("p", [(15, 2.5), (15, 6.5)], False), ("r", 6, 6.5, 12, 6.5, 2),
                 ("p", [(9, 13), (10, 16.5), (14, 16.5), (15, 13)], False), ("p", [(12, 16.5), (12, 21.5)], False)],
    "garantia": [("p", ESCUDO, True), ("p", [(8.6, 12), (11, 14.4), (15.6, 9.6)], False)],
    "siguiente": [("p", [(3.5, 12), (19.5, 12)], False), ("p", [(14, 6.5), (19.5, 12), (14, 17.5)], False)],
    "borrador": [("p", [(14.5, 4), (20, 9.5), (9.5, 20), (4, 20), (4, 14.5)], True), ("p", [(12, 6.5), (17.5, 12)], False)],
    "atencion": [("p", [(12, 3.8), (21.2, 19.6), (2.8, 19.6)], True), ("p", [(12, 9.6), (12, 14)], False), ("c", 12, 16.8, 0.35)],
    "hilo": [("p", [(3.5, 20.5), (16.4, 7.6)], False), ("c", 18, 6, 2),
             ("b", (19.4, 7.4), (21, 12), (13, 11), (12, 15.5)), ("b", (12, 15.5), (11.2, 19.4), (17.5, 20.5), (20.5, 17.5))],
    # Acciones: reemplazan los símbolos de texto (💾 📁 🔍 ↻ …) que hoy dependen de la fuente.
    "guardar": [("r", 4, 3.5, 16, 17, 2.2), ("p", [(8, 3.5), (8, 8.5), (15, 8.5), (15, 3.5)], False), ("r", 7.5, 13, 9, 7.5, 1.2)],
    "carpeta": [("p", [(3, 7), (3, 18.5), (4.5, 20), (19.5, 20), (21, 18.5), (21, 9.5), (19.5, 8), (11.5, 8), (9.5, 5.5), (4.5, 5.5)], True)],
    "documento": [("p", [(6, 3), (14, 3), (19, 8), (19, 21), (6, 21)], True), ("p", [(14, 3), (14, 8), (19, 8)], False),
                  ("p", [(9, 13), (16, 13)], False), ("p", [(9, 16.5), (14, 16.5)], False)],
    "adjunto": [("p", [(8, 8), (8, 16.5)], False), ("a", 12, 16.5, 4, 180, 0), ("p", [(16, 16.5), (16, 6.5)], False),
                ("a", 13.5, 6.5, 2.5, 0, -180), ("p", [(11, 6.5), (11, 15)], False)],
    "agregar": [("p", [(12, 5), (12, 19)], False), ("p", [(5, 12), (19, 12)], False)],
    "eliminar": [("p", [(4, 6.5), (20, 6.5)], False), ("p", [(9.5, 6.5), (9.5, 4), (14.5, 4), (14.5, 6.5)], False),
                 ("p", [(6, 6.5), (7, 20.5), (17, 20.5), (18, 6.5)], False), ("p", [(10, 10.5), (10, 16.5)], False),
                 ("p", [(14, 10.5), (14, 16.5)], False)],
    "buscar": [("c", 10.5, 10.5, 6), ("p", [(15, 15), (20.5, 20.5)], False)],
    "recargar": [("a", 12, 12, 7.5, 0, 320), ("p", [(17.6, 2.8), (17.75, 7.2), (13.4, 7.3)], False)],
    "deshacer": [("p", [(9, 5), (4.5, 9.5), (9, 14)], False), ("p", [(4.5, 9.5), (14.5, 9.5)], False),
                 ("a", 14.5, 14.5, 5, 270, 450), ("p", [(14.5, 19.5), (9, 19.5)], False)],
    "cerrar": [("p", [(6, 6), (18, 18)], False), ("p", [(18, 6), (6, 18)], False)],
    "copiar": [("r", 8, 8, 12, 12.5, 2), ("p", [(15.5, 8), (15.5, 5), (14, 3.5), (5.5, 3.5), (4, 5), (4, 15), (5.5, 16.5), (8, 16.5)], False)],
    "visto": [("p", [(5, 12.5), (9.8, 17.2), (19, 7.5)], False)],
    "luna": [("a", 12, 12, 9, 0, 270), ("a", 16.5, 7.5, 6.36, 225, 45)],
    "sol": [("c", 12, 12, 4)] + [("p", [(12 + 7 * math.cos(math.radians(g)), 12 + 7 * math.sin(math.radians(g))),
                                       (12 + 9.5 * math.cos(math.radians(g)), 12 + 9.5 * math.sin(math.radians(g)))], False)
                                 for g in range(0, 360, 45)],
}

NOMBRES = {
    "descargar": "Descargar", "revisar": "Revisar", "comunicar": "Comunicar", "resolver": "Resolver", "informar": "Informar",
    "meta4": "Meta 4", "contactos": "Contactos", "anonimizador": "Anonimizador", "ajustes": "Ajustes", "criterio": "Tu criterio",
    "visado": "Visado", "excluido": "Excluido", "candado": "CC fijo", "bitacora": "Bitácora", "conexion": "Conexión Chrome",
    "garantia": "Garantía", "siguiente": "Siguiente paso", "borrador": "Borrador", "atencion": "Bloqueo", "hilo": "Flow",
    "guardar": "Guardar", "carpeta": "Carpeta", "documento": "Documento", "adjunto": "Adjunto", "agregar": "Agregar",
    "eliminar": "Eliminar", "buscar": "Buscar", "recargar": "Recargar", "deshacer": "Deshacer", "cerrar": "Cerrar",
    "copiar": "Copiar", "visto": "Visto", "luna": "Tema oscuro", "sol": "Tema claro",
}


def polilineas(prims):
    out = []
    for p in prims:
        if p[0] == "p":
            pts = list(p[1]) + ([p[1][0]] if p[2] else [])
            out.append(pts)
        elif p[0] == "c":
            _, cx, cy, r = p
            n = max(10, int(r * 7))
            out.append([(cx + r * math.cos(2 * math.pi * i / n), cy + r * math.sin(2 * math.pi * i / n)) for i in range(n + 1)])
        elif p[0] == "a":
            _, cx, cy, r, g0, g1 = p
            n = max(6, int(abs(g1 - g0) / 12))
            out.append([(cx + r * math.cos(math.radians(g0 + (g1 - g0) * i / n)), cy + r * math.sin(math.radians(g0 + (g1 - g0) * i / n))) for i in range(n + 1)])
        elif p[0] == "b":
            _, a, b, c, e = p
            pts = []
            for i in range(17):
                t = i / 16
                u = 1 - t
                pts.append((u**3 * a[0] + 3 * u * u * t * b[0] + 3 * u * t * t * c[0] + t**3 * e[0],
                            u**3 * a[1] + 3 * u * u * t * b[1] + 3 * u * t * t * c[1] + t**3 * e[1]))
            out.append(pts)
        elif p[0] == "r":
            _, x, y, w, h, rd = p
            pts = []
            for cx, cy, g in [(x + w - rd, y + rd, 270), (x + w - rd, y + h - rd, 0), (x + rd, y + h - rd, 90), (x + rd, y + rd, 180)]:
                pts += [(cx + rd * math.cos(math.radians(g + 90 * i / 4)), cy + rd * math.sin(math.radians(g + 90 * i / 4))) for i in range(5)]
            out.append(pts + [pts[0]])
    return out


def svg_cuerpo(prims):
    partes = []
    for p in prims:
        if p[0] == "c":
            partes.append(f'<circle cx="{p[1]}" cy="{p[2]}" r="{p[3]}"/>')
        elif p[0] == "r":
            partes.append(f'<rect x="{p[1]}" y="{p[2]}" width="{p[3]}" height="{p[4]}" rx="{p[5]}"/>')
        else:
            for pl in polilineas([p]):
                d = "M" + " L".join(f"{x:.2f} {y:.2f}" for x, y in pl)
                partes.append(f'<path d="{d}"/>')
    return "".join(partes)


def main(destino):
    d = Path(destino)
    d.mkdir(parents=True, exist_ok=True)
    svgs = {k: svg_cuerpo(v) for k, v in ICONOS.items()}
    (d / "iconos.json").write_text(json.dumps({"svg": svgs, "nombres": NOMBRES}, ensure_ascii=False), encoding="utf-8")
    # Rust: cada ícono es una lista de polilíneas en la grilla de 24.
    nombres = ", ".join(f'"{k}"' for k in ICONOS)
    lineas = ["//! Íconos de Flow trazados con el pintor de egui. ARCHIVO GENERADO por tools/iconos/iconos.py: no editar a mano.", "",
              "pub type Trazo = &'static [(f32, f32)];", "",
              "#[cfg_attr(not(test), allow(dead_code))]",
              f"pub const NOMBRES: [&str; {len(ICONOS)}] = [{nombres}];", "",
              "pub fn trazos(nombre: &str) -> &'static [Trazo] {", "    match nombre {"]
    for k, v in ICONOS.items():
        pls = polilineas(v)
        cuerpo = ", ".join("&[" + ", ".join(f"({float(x):.2f}, {float(y):.2f})" for x, y in pl) + "]" for pl in pls)
        lineas.append(f'        "{k}" => &[{cuerpo}],')
    lineas += ["        _ => &[],", "    }", "}", "",
               "/// Dibuja el ícono `nombre` en `rect` (cuadrado) con el color y grosor dados.",
               "pub fn pintar(p: &egui::Painter, rect: egui::Rect, nombre: &str, color: egui::Color32, grosor: f32) {",
               "    let s = rect.width() / 24.0;",
               "    for t in trazos(nombre) {",
               "        let pts: Vec<egui::Pos2> = t.iter().map(|(x, y)| rect.min + egui::vec2(x * s, y * s)).collect();",
               "        p.add(egui::Shape::line(pts, egui::Stroke::new(grosor, color)));",
               "    }",
               "}",
               "",
               "/// Reserva un cuadrado de `lado` puntos en la fila y dibuja el ícono.",
               "pub fn icono(ui: &mut egui::Ui, nombre: &str, lado: f32, color: egui::Color32) -> egui::Response {",
               "    let (r, resp) = ui.allocate_exact_size(egui::vec2(lado, lado), egui::Sense::hover());",
               "    pintar(ui.painter(), r, nombre, color, (lado / 24.0 * 1.75).max(1.2));",
               "    resp",
               "}", "",
               "#[cfg(test)]",
               "mod tests {",
               "    use super::*;",
               "",
               "    #[test]",
               f"    fn hay_{len(ICONOS)}_iconos_dentro_de_la_grilla() {{",
               f"        assert_eq!(NOMBRES.len(), {len(ICONOS)});",
               "        for n in NOMBRES {",
               "            let t = trazos(n);",
               "            assert!(!t.is_empty(), \"{n} sin trazos\");",
               "            for pl in t {",
               "                assert!(pl.len() >= 2, \"{n}: trazo de un punto\");",
               "                assert!(pl.iter().all(|(x, y)| (0.0..=24.0).contains(x) && (0.0..=24.0).contains(y)), \"{n} sale de la grilla\");",
               "            }",
               "        }",
               "        assert!(trazos(\"no-existe\").is_empty());",
               "    }",
               "}", ""]
    (d / "iconos.rs").write_text("\n".join(lineas), encoding="utf-8")
    print(len(ICONOS), "íconos")


if __name__ == "__main__":
    main(sys.argv[1])
