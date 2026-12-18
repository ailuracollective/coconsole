# Critica de coconsole

## Caracteristicas que debería tener `core`

- **Alta cohesión**, cada modulo contiene responsabilidades relacionadas.
- **Bajo acoplamiento**, cambiar un módulo no obliga a cambiar otros innecesariamente.
- **Independencia**, no debe depender directamente de intrefaces grafica, bases de datos, o proveedores externos.
    1. Separación clara entre dominion e infraestructura.
    2. Dependencia dirigidas hacia asbtracciones estables.
    3. Adaptadores intercambiables.
    4. Interfaces píblicas controladas.
- **Consistencia**, las operaciones respetan las mismas reglas y garantias que n pueden romperse.
    1. Invariantes explícitas.
    2. Validación centralizada.
    3. Estados válidos representados correctamente.
    4. Operaciones atómicas cuando corresponda.
    5. Gestión consistente de errores.
- **Extensiblidad**, se puede modificar constantemente sin modificar el nucleo.
- **Testeabilidad** , las reglas pueden verificarse de manera aislada y reproducible.
    1. Pruebas unitarias y de integración.
    2. Determinismo cuando sea posible
    3. Inyección de dependencias justificada.
    4. Validación automatizada.
    5. Comportamientos obserbables.
- **Previsibilidad**, los resultados, errores y efectos de las operaciones son comprensibles.
- **Eficiencia**, el core evita trabajo , asignaciones y dependencias innecesarias.
- **Evolutividad**, es posiblem cambiar su implementacion sin romper innecesariamente a sus consumidores.
    1. API estable y pequeña.
    2. Compatibilidad controlada.
    3. Migraciones definidas.
    4. Extension de modificaciones invasivas.
    5. Documentacion de dicisiones arquitectonicas
- **Componibilidad**, sus capacidades pueden convinarse sin generar dependencias circulares.
    1. Contratos explícitos.
    2. Responsabilidades delimitadas.
    3. Extensiones bien definidas.
    4. Composicion predecibiles
    5. Conflictos detectados tempranamente.
- **Operabilidad**
    1. Ciclo de vida definido.
    2. Gestión de recursos.
    3. Manejo de concurrencia (según el caso).
    4. Logs, méticasy diagnósticos (según el caso).

