"""Compara el Informe de Residencia de la herramienta con la planilla final del mes.

Uso (local, con los archivos del usuario; no copiar los Excel al repositorio):
    python -I tools/comparar_residencia.py INFORME.xlsx CONTROL.xlsx FINAL.xlsx [--json salida.json]

Imprime solo agregados: conteos por columna, cotejo, alertas y hojas. No imprime nombres, RUT ni RIT.
"""
import argparse
import datetime as dt
import json
import re
import sys
import unicodedata
from collections import Counter, defaultdict

import openpyxl

COLS = "ABCDEFGHIJKLMNOPQRSTUVWXY"
HOJAS = ("CUMPLIMIENTO", "ESPERA")


def norm(v):
    if v is None:
        return ""
    s = unicodedata.normalize("NFD", str(v).strip().upper())
    s = "".join(c for c in s if unicodedata.category(c) != "Mn")
    return re.sub(r"\s+", " ", s)


def rut(v):
    return re.sub(r"[^0-9K]", "", norm(v)).lstrip("0")


def fila_encabezado(ws):
    for r in range(1, 6):
        if norm(ws.cell(r, 7).value) == "NOMBRE NNA":
            return r
    raise ValueError(f"{ws.title}: no se encontró el encabezado NOMBRE NNA en las filas 1-5")


def leer(libro):
    filas = {}
    for h in HOJAS:
        ws = libro[h]
        e = fila_encabezado(ws)
        for i, r in enumerate(ws.iter_rows(min_row=e + 1, values_only=True), start=e + 1):
            r = list(r) + [None] * (25 - len(r))
            if not r[6]:
                continue
            filas.setdefault((rut(r[10]), norm(r[12])), (h, i, r))
    return filas


def igual(a, b):
    if isinstance(a, dt.datetime) or isinstance(b, dt.datetime):
        return a == b
    return norm(a) == norm(b)


def emparejar(inf, fin):
    pares = [(inf[k], fin[k]) for k in inf.keys() & fin.keys()]
    resto_i = {k: v for k, v in inf.items() if k not in fin}
    resto_f = {k: v for k, v in fin.items() if k not in inf}
    por_rut = defaultdict(list)
    for k in resto_f:
        por_rut[k[0]].append(k)
    for k in list(resto_i):
        cands = por_rut.get(k[0], [])
        if k[0] and len(cands) == 1 and cands[0] in resto_f:
            pares.append((resto_i.pop(k), resto_f.pop(cands[0])))
    por_nombre = {norm(v[2][6]): k for k, v in resto_f.items()}
    for k in list(resto_i):
        n = norm(resto_i[k][2][6])
        if n in por_nombre and por_nombre[n] in resto_f:
            pares.append((resto_i.pop(k), resto_f.pop(por_nombre.pop(n))))
    return pares, list(resto_i.values()), list(resto_f.values())


def control(libro):
    hoja_cambios = libro["Cambios"]
    cambios = {}
    for r in hoja_cambios.iter_rows(min_row=2, values_only=True):
        cambios.setdefault((r[2], r[3], r[5]), r[6])
    cotejo = {}
    for r in libro["Cotejos"].iter_rows(min_row=2, values_only=True):
        m = re.match(r"(Cumplimiento|Espera) fila (\d+)", str(r[2] or ""))
        if m:
            cotejo[(m.group(1).upper(), int(m.group(2)))] = r[0]
    alertas = Counter(r[0] for r in libro["Alertas"].iter_rows(min_row=2, values_only=True) if r[0])
    return cambios, cotejo, alertas


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("informe")
    ap.add_argument("control")
    ap.add_argument("final")
    ap.add_argument("--json")
    a = ap.parse_args()
    li, lc, lf = (openpyxl.load_workbook(p) for p in (a.informe, a.control, a.final))
    inf, fin = leer(li), leer(lf)
    cambios, cotejo, alertas = control(lc)
    pares, solo_i, solo_f = emparejar(inf, fin)

    por_col = Counter()
    for x, y in pares:
        for c in range(1, 24):
            if not igual(x[2][c], y[2][c]):
                por_col[COLS[c]] += 1
    celdas = len(pares) * 23

    w = Counter()
    for x, y in pares:
        accion = cambios.get((x[0].capitalize(), x[1], "W"), "SIN CAMBIO")
        estado = cotejo.get((x[0], x[1]), "VINCULADO")
        w[(estado, "igual" if x[2][22] == y[2][22] else "distinto", accion)] += 1

    q_si = lambda filas: {rut(v[2][10]) for v in filas.values() if norm(v[2][16]) == "SI"}  # noqa: E731
    ob = set()
    if "NNA con Orden de Busqueda" in lf.sheetnames:
        ws = lf["NNA con Orden de Busqueda"]
        e = next((r for r in range(1, 6) if norm(ws.cell(r, 6).value) == "RUT NNA"), 1)
        ob = {rut(r[5]) for r in ws.iter_rows(min_row=e + 1, values_only=True) if r[4]}

    salida = {
        "filas": {"informe": len(inf), "final": len(fin), "pareadas": len(pares),
                  "solo_informe": len(solo_i), "solo_final": len(solo_f)},
        "solo_informe_por_cotejo": dict(Counter(cotejo.get((v[0], v[1]), "?") for v in solo_i)),
        "acuerdo_celdas_pct": round(100 * (celdas - sum(por_col.values())) / celdas, 2) if celdas else None,
        "diferencias_por_columna": dict(sorted(por_col.items())),
        "W": {" · ".join(k): n for k, n in w.most_common()},
        "Q": {"si_informe": len(q_si(inf)), "si_final": len(q_si(fin)), "hoja_ob_final": len(ob),
              "final_q_igual_ob": q_si(fin) == ob},
        "alertas_control": dict(alertas),
        "hojas": {"informe": li.sheetnames, "final": lf.sheetnames},
    }
    texto = json.dumps(salida, ensure_ascii=False, indent=1)
    print(texto)
    if a.json:
        with open(a.json, "w", encoding="utf-8") as f:
            f.write(texto)
    return 0


if __name__ == "__main__":
    sys.exit(main())
