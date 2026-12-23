---
trigger: always_on
description: Reglas Obligatorias y Anti-Patrones — forgemesh
---
# Reglas Obligatorias del Proyecto (forgemesh)
## Condiciones y Flujo de Trabajo
- REGLA INQUEBRANTABLE MeshForge->Roblox UI: Cuando el usuario pide crear una UI en MeshForge y probarla en Roblox Studio, JAMAS crear un script Luau hardcodeado para subirla/reconstruirla/arreglarla en Studio. El objetivo SIEMPRE es validar y mejorar las herramientas universales de MeshForge (`roblox_ui_import` MCP / `meshforge roblox-ui-import` CLI / `.rbxmx` / `shapes.rs` / plugin Zero-HTTP) para que cualquier IA futura importe cualquier UI 1:1 sin errores ni hardcodeo.
- REGLA DE QA DEL IMPORTADOR: Al probar el importador MeshForge -> Roblox Studio, el agente critico DEBE auditar **paridad 1:1 del importador** (`Preview MeshForge` vs `Roblox Studio Edit + Play`: layout, rotacion sin fugas, fuentes/italic, `TextTransparency`/`UIStroke`, SVG paths/arcos/recortes, patrones/glows/rims, ultrawide/TopBar `ScreenInsets`, Z-order y `0` errores consola) — NO perder iteraciones criticando si la UI de prueba "esta bonita" o rehaciendo arte.
