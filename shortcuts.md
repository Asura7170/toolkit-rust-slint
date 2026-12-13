# Atajos de teclado

Valores por defecto. Los acordes globales se cambian en **Settings → Hotkeys**: cada uno necesita Ctrl, Alt, Shift o Win más una tecla (letra, dígito, F1–F12, Space, Enter o Tab). Ningún atajo abre el Popup: aparece solo cuando termina una selección.

## 1. Atajos globales

| Atajo | Acción |
| --- | --- |
| `Alt+Space` | Abrir o cerrar el Bar |
| `Ctrl+Alt+F10` | Abrir Capture (delimitar una zona de pantalla) |
| `Ctrl+Shift+L` | Mostrar u ocultar la Loupe independiente |

## 2. Secuencia directa (Direct shortcut)

Ejecuta la Action directa configurada (por defecto, **Translate**) sobre la selección copiada. Requiere el Popup automático activado y una copia verificada idéntica; en fullscreen no actúa nunca.

| Plataforma | Atajo |
| --- | --- |
| Windows | `Ctrl+C` dos veces dentro de 300 ms (ajustable entre 200 y 500 ms) |
| Linux | Doble pulsación de `Ctrl+Alt+C` dentro de la misma ventana; una sola pulsación actúa al expirar la ventana |

## 3. Bar

| Tecla | Acción |
| --- | --- |
| `↓` / `↑` | Mover la fila seleccionada |
| `Enter` | Activar la fila seleccionada |
| `Esc` | Cerrar el Bar |
| Escribir | Filtrar los resultados; la selección vuelve a la primera fila |

## 4. Popup

El Popup no tiene atajo de apertura: aparece al terminar la selección (soltar el ratón, selección por teclado asentada o doble clic en una palabra).

| Tecla | Acción |
| --- | --- |
| `Esc` | Cerrar el Popup |

Si la selección se vacía (por ejemplo, al seguir escribiendo), el Popup se cierra solo.

## 5. Capture

| Tecla | Acción |
| --- | --- |
| `↑` `↓` `←` `→` | Mover el cursor de teclado 10 px (la primera pulsación parte del centro de la pantalla) |
| `Shift` + flechas | Mover el cursor 1 px (ajuste fino) |
| `Enter` o `Space` | Primera pulsación: fijar el ancla. Segunda: completar la zona |
| `Esc` | Cancelar Capture |

Con el ratón: arrastrar para delimitar la zona.

## 6. Escape en el resto de ventanas

| Ventana | Acción con `Esc` |
| --- | --- |
| Loupe independiente | Ocultarla |
| Selector de color | Detenerlo |
| Alerta de Timer | Descartarla |
| New Action | Cancelar la edición |

## 7. Botones con foco

| Tecla | Acción |
| --- | --- |
| `Space` o `Enter` | Activar el botón con foco (ActionButton e IconTile, por ejemplo los iconos del editor de Actions) |