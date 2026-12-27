# Scanor

Gestor avanzado de impresoras y escáneres para Linux, Windows y macOS.

![Inicio](capturas/inicio.png)

## Qué hace

- **Escanear** por red sin controladores (AirPrint / eSCL) o con el controlador del sistema (SANE, WIA).
- **Mesa de escaneo**: ordenar, girar, recortar, mejorar y volver al original cada página, con deshacer.
- **Salida** en PDF (una o varias páginas), JPG, PNG o TIFF, con tamaño de hoja, orientación, márgenes, color y resolución configurables.
- **Imprimir** una cola ordenable de PDF, imágenes y texto, por red (IPP) o por las colas del sistema.
- **Estado** de la impresora, tóner y tinta, trabajos en cola, historial y perfiles de escaneo.
- **Temas e idiomas**: siete temas de color; español, inglés, portugués y francés.

## Capturas

| Escanear | Imprimir |
|---|---|
| ![Escanear](capturas/escanear.png) | ![Imprimir](capturas/imprimir.png) |

| Tema claro | Ajustes |
|---|---|
| ![Tema claro](capturas/tema-claro.png) | ![Ajustes](capturas/ajustes.png) |

| Trabajos | Mantenimiento |
|---|---|
| ![Trabajos](capturas/trabajos.png) | ![Mantenimiento](capturas/mantenimiento.png) |

## Descargas

GitHub Actions compila Scanor en cada subida para:

| Sistema | Intel / AMD | ARM |
|---|---|---|
| Linux | `scanor-linux-x86_64` | `scanor-linux-arm64` |
| Windows | `scanor-windows-x86_64` | `scanor-windows-arm64` |
| macOS | `scanor-macos-x86_64` | `scanor-macos-arm64` |

Los paquetes salen en la pestaña «Actions». Al crear una etiqueta `v1.0.0` (o similar) se publica una versión con todos ellos.

En Windows, Scanor prueba DirectX/Vulkan, después OpenGL y, si nada funciona, el modo por software, y recuerda el que funcionó.

## Compilar

```
cargo build --release
```

El programa queda en `target/release/scanor`.

Para rehacer las capturas (sin datos personales):

```
scanor --screenshot capturas/inicio.png --pagina inicio --anonimo
scanor --screenshot capturas/escanear.png --pagina escanear --ejemplo --anonimo
```
