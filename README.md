# Atajos de teclado personalizados

Programa en Rust que queda ejecutándose en segundo plano y escucha atajos de teclado globales. Cuando se pulsa una combinación configurada, ejecuta la acción asociada. Por ejemplo, la configuración incluida permite abrir una terminal o Visual Studio Code en la carpeta activa del Explorador de archivos.

## Uso básico

1. Deja `hotkeysCustomer.exe` y `data.json` juntos en la misma carpeta. El programa carga la configuración desde el `data.json` que está junto al ejecutable.
2. Ejecuta `hotkeysCustomer.exe`. En Windows, el programa seguirá escuchando los atajos mientras esté abierto.
3. Para iniciar el programa automáticamente al iniciar sesión, ejecuta `dist\Instalar.bat`. Para quitar ese inicio automático, ejecuta `dist\Desinstalar.bat`.

Los atajos y sus acciones se configuran en `dist\data.json`. Cada elemento contiene:

- `atajo`: teclas que deben pulsarse a la vez, usando los nombres de tecla de `rdev` separados por `+`; por ejemplo, `ControlLeft + Alt + KeyT`.
- `descripcion`: texto que explica el atajo.
- `winAccion`: acción de Windows. Por ejemplo, `start cmd.exe /actualDirFileManager` abre una terminal en la carpeta activa del Explorador.

Después de editar el JSON, guarda los cambios y vuelve a iniciar el ejecutable para que cargue la nueva configuración.

## Compilar

Desde la carpeta raíz del proyecto, en Símbolo del sistema (CMD), ejecuta:

Si ja se estava ejecutando un hotkeysCustomer.exe:

```bat
cargo build --release --bin hotkeysCustomer && taskkill /f  /im hotkeysCustomer.exe  && copy /Y target\release\hotkeysCustomer.exe dist\hotkeysCustomer.exe
```

Si no hay ningún hotkeysCustomer.exe ejecutandose:

```bat
cargo build --release --bin hotkeysCustomer && copy /Y target\release\hotkeysCustomer.exe dist\hotkeysCustomer.exe
```

El comando genera una compilación optimizada y copia `hotkeysCustomer.exe` a `dist\`. Asegúrate de que `dist\data.json` esté junto al ejecutable antes de iniciarlo.
