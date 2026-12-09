<div align="center">

# iconforge

**Convierte cualquier logo en un ícono estilo macOS Big Sur, automáticamente.**

[Read in English](README.md)

![Logos a la izquierda y los íconos que hizo iconforge a la derecha](assets/showcase.png)

</div>

iconforge mira un logo, deduce qué tipo de logo es y lo rediseña como una placa
redondeada (squircle) con el color de la marca, el símbolo encima, una sombra
suave y un brillo de vidrio. No hace falta configurar nada: los nueve íconos de
arriba salieron de un solo comando con todas las opciones por defecto.

En Windows también lee el ícono de cualquier programa o acceso directo: le das
un `.exe` o un `.lnk` y te devuelve el `.ico` rediseñado.

## Por qué

Quería que el escritorio de mi Windows combinara con un dock estilo macOS, así
que rediseñé a mano cada ícono: elegir el color de la marca, recortar el
símbolo, pintarlo de blanco y arreglar los casos raros. iconforge es ese
proceso escrito como código, para que la computadora tome esas decisiones sola.

## Qué hace

- **Detecta el estilo solo.** Mide cada logo (tono de la marca, cuánto es
  blanco, negro, color o sombreado, si es redondo, si es pixel art) y elige uno
  de seis estilos. Con `--explain` te dice por qué.
- **Colores de la marca.** El tono dominante se vuelve el degradado de la
  placa. Si el logo tiene dos tonos fuertes, el degradado es diagonal entre
  ambos.
- **Respeta los detalles.** Quita los aros de los logos redondos, mantiene los
  bordes duros del pixel art e ignora las manchas del borde.
- **Archivos `.ico` correctos**, de 16 a 256 px, hechos para que Windows 11
  nunca los pinte como cuadros negros.
- **Lee apps de Windows**: `.exe`, `.lnk`, `.url` y `.dll`.
- **Hojas de comparación** (`--sheet`) con el antes y el después.
- Todo se puede **ajustar a mano**: estilo, colores, tamaño y recorte.

## Instalación

```sh
cargo install --git https://github.com/ESRAVEN3/iconforge iconforge-cli
```

O descarga `iconforge.exe` desde los [releases](https://github.com/ESRAVEN3/iconforge/releases).

## Uso

```sh
iconforge logos/                       # todas las imágenes de una carpeta
iconforge "C:\Windows\System32\notepad.exe"
iconforge logo.png --explain           # qué detectó y por qué
iconforge logo.png --mode light --colors "#ff3d8b,#6b57ff" --diagonal
iconforge logos/ --sheet antes-despues.png
```

La lista completa de opciones y la explicación detallada del algoritmo (cómo
mide el logo, cómo elige el estilo, cómo dibuja la placa y el detalle del
`.ico`) están en el [README en inglés](README.md#how-it-works).

## Licencia

[MIT](LICENSE)
