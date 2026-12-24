<div align="center">

<img src="docs/banner.png" alt="Game Translator: subtítulos en tu idioma encima de tus videojuegos" width="100%">

**Traduce en vivo los videojuegos que solo están en inglés.**<br>
Lee el texto de la pantalla y muestra la traducción junto al original, sin modificar el juego.

![Windows 10 y 11](https://img.shields.io/badge/Windows-10%20%7C%2011-1f6feb)
![Hecho en Rust](https://img.shields.io/badge/Rust-2021-b7410e)
![Versión 0.12.1](https://img.shields.io/badge/versi%C3%B3n-0.12.1-ffca46)
![Traducción con DeepL](https://img.shields.io/badge/traducci%C3%B3n-DeepL%20API-0f2b46)

[**Descargar**](../../releases/latest) · [Empezar](#empezar-paso-a-paso) · [Clave gratis de DeepL](#1-consigue-tu-clave-gratis-de-deepl) · [Problemas comunes](#problemas-comunes) · [English](README.en.md)

</div>

---

## ¿Qué hace?

Muchos juegos no traen español. Game Translator lee las misiones, los diálogos y las decisiones que aparecen en inglés y te muestra la traducción mientras juegas.

- **Dos modos.** Marca solo las zonas que te interesan o traduce toda la pantalla.
- **Junto al original.** La traducción puede ir debajo de cada línea, arriba, abajo o a un lado.
- **A tu gusto.** Cambia tamaño, color y posición. También puedes arrastrarla en pantalla y agrandarla con la rueda del ratón.
- **Un perfil por juego,** con sus propias zonas y ajustes.
- **Sin ruido.** Deja fuera el chat o el minimapa y filtra teclas y contadores.
- **Atajos globales** e icono junto al reloj, para no salir del juego.
- **Cuida tu cuota.** No vuelve a pedir lo que ya tradujo en la sesión.

De fábrica traduce **de inglés a español**. Con **Invertir idiomas** pasas de español a inglés, y puedes elegir otros idiomas. Si falta el lector de texto de alguno, el programa ofrece instalarlo.

<div align="center">
<img src="docs/inicio.png" alt="Pantalla de inicio con los dos modos" width="49%">
<img src="docs/zonas.png" alt="Configuración de zonas" width="49%">
</div>

## Qué necesitas

| | |
|---|---|
| **Sistema** | Windows 10 (versión 2004 o posterior) u 11, de 64 bits |
| **Juego** | En **ventana** o **ventana sin bordes**. La pantalla completa exclusiva tapa las traducciones |
| **Internet** | Para traducir con DeepL |
| **Clave de DeepL** | Con el plan gratuito de DeepL. Se explica en el paso 1 |
| **Lector de texto (OCR)** | Viene con Windows para tu idioma. Si falta el del juego, se instala desde el programa |

## Empezar paso a paso

### 1. Consigue tu clave gratis de DeepL

La traducción la hace [DeepL](https://www.deepl.com), y cada persona usa su propia clave.

> [!TIP]
> **DeepL tiene un plan gratuito que puedes aprovechar para jugar.** Incluye una cantidad de texto sin costo, y Game Translator la cuida: no vuelve a pedir lo que ya tradujo en la sesión. En **Idioma y DeepL** ves cuánto llevas usado.

1. Entra en [deepl.com/pro-api](https://www.deepl.com/pro-api#api-pricing) y elige la opción **gratis de la API**. DeepL indica que no pide tarjeta.
2. Crea la cuenta. Si ya usas el traductor de DeepL, es posible que debas crear otra para la API.
3. Abre [**API Keys**](https://www.deepl.com/your-account/keys) en tu cuenta y copia la clave.

En su [página de planes](https://www.deepl.com/pro-api#api-pricing) puedes ver cuánto texto gratis incluye hoy.

> [!IMPORTANT]
> Tu clave es personal: no la compartas ni la muestres en capturas o directos.

### 2. Descarga el programa

Baja el archivo `.exe` desde [**Releases**](../../releases/latest) y ábrelo. No necesita instalación.

> [!NOTE]
> El ejecutable no tiene firma digital, así que Windows puede mostrar un aviso la primera vez. Si prefieres no usarlo, puedes [compilarlo tú](#compilar-desde-el-código).

### 3. Pega la clave

En **Idioma y DeepL**, pega la clave y pulsa **Guardar clave**. Con **Probar y consultar consumo** compruebas que funciona y cuánto has gastado.

<div align="center"><img src="docs/deepl.png" alt="Sección Idioma y DeepL" width="70%"></div>

### 4. Revisa el idioma del juego

En **Idioma y DeepL**, elige el idioma en que está el juego y al que quieres traducir. La misma clave de DeepL sirve para todos.

Si dice **falta instalarlo**, pulsa **Instalar lector** y acepta el permiso de Windows. Verás la etapa, el tiempo y el porcentaje que informe Windows. Puede tardar varios minutos; si pasan tres sin novedades, el programa te avisa. Al terminar, el programa hace una lectura de prueba. Puedes repetirla cuando quieras con **Comprobar**.

<div align="center"><img src="docs/ocr.png" alt="Aviso de lector pendiente con el botón para instalarlo" width="70%"></div>

<div align="center"><img src="docs/instalando.png" alt="Barra de progreso durante la instalación del lector" width="70%"></div>

### 5. Elige qué traducir

En **Inicio**, selecciona la ventana del juego en **Fuente de captura** y luego un modo:

| Modo | Cuándo usarlo | Qué hacer |
|---|---|---|
| **Por zonas** | Quieres solo misiones, diálogos o decisiones. Gasta menos cuota | En **Zonas**, pulsa **Marcar zona** y arrastra sobre el texto |
| **Toda la pantalla** | Quieres traducir todo | Pulsa **Excluir chat** y marca lo que no quieras enviar |

### 6. Juega

Pulsa **Iniciar traducción** o **Ctrl + Alt + T**.

## Atajos

| Teclas | Acción |
|---|---|
| `Ctrl + Alt + T` | Iniciar o detener |
| `Ctrl + Alt + H` | Mostrar u ocultar las traducciones |
| `Ctrl + Alt + G` | Abrir el programa |

Puedes cambiarlos en **Atajos**.

## Ajustar las traducciones

- **Debajo o tapando el original:** elígelo con un interruptor, en **Inicio** si traduces toda la pantalla o en **Apariencia** si usas zonas.
- **Estilo de cada zona:** en **Apariencia** cambias tamaño, color, negrita, cursiva, alineación, contorno, sombra y fondo, con vista previa. En **Toda la pantalla** también puedes usar el estilo de cada zona en su parte de la pantalla.
- **Mover:** en **Zonas**, pulsa **Mover en pantalla**, arrastra el ejemplo y usa la rueda para el tamaño. Intro guarda y Esc cancela.
- **Capturas y videos:** para que la traducción salga en ellos, activa **Mostrar la traducción en capturas y videos** en **General**. Necesita que la fuente sea la ventana del juego.
- **Frases que no quieres traducir:** en **Idioma y DeepL**, una por línea.

<div align="center"><img src="docs/apariencia.png" alt="Estilo de cada zona con vista previa" width="70%"></div>

## Privacidad

- A DeepL se envía el **texto detectado**, no las imágenes. Las capturas se procesan en memoria.
- Si eliges **Pantalla principal**, se lee todo lo visible en el monitor, también de otras aplicaciones. Para evitarlo, elige la ventana del juego.
- Las opciones y la clave se guardan en `%LOCALAPPDATA%\GameTranslator`. La clave queda cifrada por Windows.
- Borrar el `.exe` **no borra esos datos**. Para eliminarlos usa **Datos → Borrar todo**.

## Problemas comunes

<details>
<summary><b>No veo la traducción encima del juego</b></summary>

Pon el juego en ventana o ventana sin bordes. Si sigue igual, pulsa `Ctrl + Alt + H` por si la capa está oculta.
</details>

<details>
<summary><b>La captura sale en negro</b></summary>

Algunos juegos no permiten capturar su ventana. Usa ventana sin bordes y elige **Pantalla principal** como fuente.
</details>

<details>
<summary><b>No detecta el texto o lo lee mal</b></summary>

Marca una zona más ajustada, prueba el filtro **Cualquier color** y revisa que el idioma del juego esté bien elegido. Las letras muy pequeñas o decoradas pueden fallar.
</details>

<details>
<summary><b>No se puede instalar el lector de texto</b></summary>

Hace falta internet y permiso de administrador. Si falla, pulsa **Abrir ajustes de Windows**, agrega el idioma y marca sus funciones opcionales. En equipos de empresa, la descarga puede estar bloqueada.
</details>

<details>
<summary><b>Lee el texto, pero no lo traduce</b></summary>

Pulsa **Probar y consultar consumo** en **Idioma y DeepL**. La clave puede ser incorrecta o haberse agotado la cuota.
</details>

<details>
<summary><b>¿Me pueden sancionar por usarlo?</b></summary>

El programa lee la pantalla y dibuja una ventana encima: no modifica los archivos ni la memoria del juego. Aun así, cada juego tiene sus reglas y no hay garantías. Revisa las del tuyo si es en línea.
</details>

## Compilar desde el código

Necesitas [Rust](https://rustup.rs) para Windows (MSVC) y Visual Studio Build Tools con el SDK de Windows.

```powershell
cargo build --release --locked
```

El programa queda en `target\release\game-translator.exe`. También puedes abrir `Compilar.cmd`. Para pasar las pruebas:

```powershell
cargo test --release --locked
```

## Cómo funciona

```mermaid
flowchart LR
    A[Ventana del juego] --> B[Captura en memoria]
    B --> C[OCR de Windows]
    C --> D[Filtro de teclas,<br>chat y repetidos]
    D --> E[DeepL API]
    E --> F[Traducción<br>sobre el juego]
```

## Estado del proyecto

Está en desarrollo. Las pruebas automáticas usan imágenes y traducciones simuladas, así que el resultado puede variar según el juego. Si algo falla, abre un [issue](../../issues) con el nombre del juego, tu resolución y una captura **sin tu clave**.

## Licencia

© 2026 Faber Gomez. Todos los derechos reservados.

Puedes usar el programa gratis y leer su código. **No** puedes modificarlo, volver a publicarlo, venderlo ni presentarlo como tuyo sin permiso escrito. Lee la [licencia completa](LICENSE).

**¿Quieres modificarlo o usar parte del código?** Pide permiso en un [issue](../../issues) y cuenta qué quieres hacer. Espera la autorización escrita del autor antes de empezar.

Los cambios aprobados se proponen aquí mismo, con un *pull request*, y el autor decide si entran. El permiso no incluye publicar una versión aparte, salvo que el autor lo autorice expresamente.

El código está a la vista, pero no es software de código abierto. Este repositorio es la única fuente oficial de descarga.

---

<sub>Proyecto independiente, sin relación con DeepL ni con los juegos que se mencionan. Las marcas pertenecen a sus dueños.</sub>
