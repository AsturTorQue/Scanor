# Scanor

Gestor avanzado de impresoras y escáneres para Linux, Windows y macOS.

- Escaneo por red sin controladores (AirPrint / eSCL) o con el controlador del sistema (SANE, WIA).
- Mesa de escaneo: ordenar, girar, recortar, mejorar y volver al original cada página.
- Salida en PDF (una o varias páginas), JPG, PNG o TIFF, con tamaño de hoja, márgenes, color y resolución configurables.
- Cola de impresión ordenable, impresión directa por red (IPP) o por las colas del sistema.
- Estado de la impresora, tóner y tinta, historial y perfiles.
- Varios temas e idiomas (español, inglés, portugués y francés).

## Compilar

```
cargo build --release
```

El programa queda en `target/release/scanor`.
