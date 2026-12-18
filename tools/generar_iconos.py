"""Genera los íconos de Flow Rust (U09, D15) sin dependencias externas y de forma determinista.

Diseño provisional según la recomendación de DP2 del plan de auditoría v2: un motivo común (cuadrado redondeado con
una «F» y una onda de flujo) con un color por edición. Flow (programa): azul. Extensión Integral: verde. La Lite ya
tiene íconos propios y no cambia. Para reemplazar el diseño basta cambiar `dibujar` y volver a ejecutar este script.

Salidas:
  app/recursos/iconos/flow_rust.ico        ícono multirresolución (16, 32, 48, 256) para el instalador
  app/recursos/iconos/flow_rust.res        recurso Windows (RT_ICON + RT_GROUP_ICON id 1) que enlaza app/build.rs
  app/recursos/iconos/ventana_64.rgba      64×64 RGBA para el ícono de la ventana (eframe)
  app/src/descargador/extension_integral/icons/icono{16,32,48,128}.png

Uso: python tools/generar_iconos.py [--comprobar]   (--comprobar falla si algún archivo difiere del generado)
"""

import struct
import sys
import zlib
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[1]
ICONOS = RAIZ / 'app' / 'recursos' / 'iconos'
EXTENSION = RAIZ / 'app' / 'src' / 'descargador' / 'extension_integral' / 'icons'

AZUL = (29, 78, 216)
VERDE = (4, 120, 87)
BLANCO = (255, 255, 255)
SUPER = 4  # supermuestreo por lado para suavizar bordes


def dentro_cuadrado_redondeado(x, y, radio):
    # Coordenadas normalizadas en [0, 1]; margen de 4 % y esquinas de `radio`.
    m = 0.04
    if not (m <= x <= 1 - m and m <= y <= 1 - m):
        return False
    cx = min(max(x, m + radio), 1 - m - radio)
    cy = min(max(y, m + radio), 1 - m - radio)
    return (x - cx) ** 2 + (y - cy) ** 2 <= radio ** 2


def dentro_f(x, y):
    # «F»: asta vertical y dos brazos.
    if 0.28 <= x <= 0.42 and 0.20 <= y <= 0.80:
        return True
    if 0.28 <= x <= 0.74 and 0.20 <= y <= 0.33:
        return True
    if 0.28 <= x <= 0.64 and 0.45 <= y <= 0.57:
        return True
    return False


def dentro_onda(x, y):
    # Onda de flujo a la derecha de la «F»: una franja curva.
    import math
    if not (0.50 <= x <= 0.84):
        return False
    centro = 0.72 + 0.05 * math.sin((x - 0.50) / 0.34 * 2 * math.pi)
    return abs(y - centro) <= 0.045


def dibujar(lado, color):
    """Matriz de lado×lado píxeles RGBA (filas de arriba hacia abajo)."""
    filas = []
    n = lado * SUPER
    for fy in range(lado):
        fila = []
        for fx in range(lado):
            r = g = b = a = 0
            for sy in range(SUPER):
                for sx in range(SUPER):
                    x = (fx * SUPER + sx + 0.5) / n
                    y = (fy * SUPER + sy + 0.5) / n
                    if not dentro_cuadrado_redondeado(x, y, 0.20):
                        continue
                    c = BLANCO if (dentro_f(x, y) or dentro_onda(x, y)) else color
                    r += c[0]
                    g += c[1]
                    b += c[2]
                    a += 255
            k = SUPER * SUPER
            if a:
                cubiertos = a // 255
                fila.append((r // cubiertos, g // cubiertos, b // cubiertos, a // k))
            else:
                fila.append((0, 0, 0, 0))
        filas.append(fila)
    return filas


def png(pixeles):
    lado = len(pixeles)
    crudo = b''.join(b'\x00' + bytes(v for p in fila for v in p) for fila in pixeles)

    def bloque(tipo, datos):
        return struct.pack('>I', len(datos)) + tipo + datos + struct.pack('>I', zlib.crc32(tipo + datos) & 0xFFFFFFFF)

    cabecera = struct.pack('>IIBBBBB', lado, lado, 8, 6, 0, 0, 0)
    return b'\x89PNG\r\n\x1a\n' + bloque(b'IHDR', cabecera) + bloque(b'IDAT', zlib.compress(crudo, 9)) + bloque(b'IEND', b'')


def dib(pixeles):
    """Imagen de ícono clásica: BITMAPINFOHEADER (alto doble), BGRA de abajo hacia arriba y máscara AND."""
    lado = len(pixeles)
    cabecera = struct.pack('<IiiHHIIiiII', 40, lado, lado * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    color = b''.join(bytes((p[2], p[1], p[0], p[3])) for fila in reversed(pixeles) for p in fila)
    ancho_mascara = ((lado + 31) // 32) * 4
    mascara = b''
    for fila in reversed(pixeles):
        bits = bytearray(ancho_mascara)
        for x, p in enumerate(fila):
            if p[3] == 0:
                bits[x // 8] |= 0x80 >> (x % 8)
        mascara += bytes(bits)
    return cabecera + color + mascara


def imagenes_icono(color):
    salida = []
    for lado in (16, 32, 48, 256):
        p = dibujar(lado, color)
        salida.append((lado, png(p) if lado == 256 else dib(p)))
    return salida


def ico(imagenes):
    cabecera = struct.pack('<HHH', 0, 1, len(imagenes))
    desplazamiento = 6 + 16 * len(imagenes)
    entradas, datos = b'', b''
    for lado, d in imagenes:
        entradas += struct.pack('<BBBBHHII', lado % 256, lado % 256, 0, 0, 1, 32, len(d), desplazamiento + len(datos))
        datos += d
    return cabecera + entradas + datos


def recurso(tipo, nombre, datos, banderas):
    cabecera = struct.pack('<II', len(datos), 32) + struct.pack('<HHHH', 0xFFFF, tipo, 0xFFFF, nombre)
    cabecera += struct.pack('<IHHII', 0, banderas, 0, 0, 0)
    relleno = b'\x00' * ((4 - len(datos) % 4) % 4)
    return cabecera + datos + relleno


def res(imagenes):
    """Archivo .res de 32 bits: entrada vacía inicial, un RT_ICON por tamaño y el RT_GROUP_ICON id 1."""
    salida = struct.pack('<II', 0, 32) + struct.pack('<HHHH', 0xFFFF, 0, 0xFFFF, 0) + b'\x00' * 16
    grupo = struct.pack('<HHH', 0, 1, len(imagenes))
    for i, (lado, d) in enumerate(imagenes, start=1):
        salida += recurso(3, i, d, 0x1010)
        grupo += struct.pack('<BBBBHHIH', lado % 256, lado % 256, 0, 0, 1, 32, len(d), i)
    return salida + recurso(14, 1, grupo, 0x1030)


def generados():
    flow = imagenes_icono(AZUL)
    archivos = {
        ICONOS / 'flow_rust.ico': ico(flow),
        ICONOS / 'flow_rust.res': res(flow),
        ICONOS / 'ventana_64.rgba': bytes(v for fila in dibujar(64, AZUL) for p in fila for v in p),
    }
    for lado in (16, 32, 48, 128):
        archivos[EXTENSION / f'icono{lado}.png'] = png(dibujar(lado, VERDE))
    return archivos


def main():
    comprobar = '--comprobar' in sys.argv[1:]
    distintos = []
    for ruta, datos in generados().items():
        if comprobar:
            if not ruta.is_file() or ruta.read_bytes() != datos:
                distintos.append(ruta.relative_to(RAIZ).as_posix())
            continue
        ruta.parent.mkdir(parents=True, exist_ok=True)
        ruta.write_bytes(datos)
        print(f'{ruta.relative_to(RAIZ).as_posix()}: {len(datos)} bytes')
    if comprobar:
        print('ICONOS: ' + ('PASA' if not distintos else 'FALLA ' + ', '.join(distintos)))
        return 1 if distintos else 0
    return 0


if __name__ == '__main__':
    sys.exit(main())
