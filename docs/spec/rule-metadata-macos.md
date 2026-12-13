# macOS rule metadata

These attributes extend the common [placement rule attributes](rules.md).
They are observations, not commands. Missing system values remain unavailable;
a predicate never matches an unavailable value.

## Identifiers and geometry

A display's common `identifier` is its system display UUID when available.
A window's common `identifier` is its Window Server number written as a decimal
string. Process IDs and window numbers are temporary. A window's
`application.identifier` is the bundle identifier when available.

Full display bounds are reported after rotation. Work-area bounds account for
the visible frame and secondary menu bars. Window positions and sizes come from
Accessibility without rounding before rule evaluation.

## Display extensions

| Attribute                      | Type    | Meaning                                     |
| ------------------------------ | ------- | ------------------------------------------- |
| `metadata.macos.rotation`      | number  | System-reported display rotation in degrees |
| `metadata.macos.vendor_id`     | number  | System-reported vendor number               |
| `metadata.macos.model_id`      | number  | System-reported model number                |
| `metadata.macos.serial_number` | number  | System-reported serial number               |
| `metadata.macos.pixel_width`   | number  | Physical display width in pixels            |
| `metadata.macos.pixel_height`  | number  | Physical display height in pixels           |
| `metadata.macos.builtin`       | boolean | Whether the display is built in             |
| `metadata.macos.main`          | boolean | Whether the display is the primary display  |

Vendor, model, and serial values are reported as the system provides them;
they do not by themselves guarantee a unique display identity.

## Window extensions

| Attribute                  | Type    | Meaning                                           |
| -------------------------- | ------- | ------------------------------------------------- |
| `metadata.macos.role`      | string  | Accessibility role, such as `AXWindow`            |
| `metadata.macos.subrole`   | string  | Accessibility subrole, such as `AXStandardWindow` |
| `metadata.macos.minimized` | boolean | Accessibility's minimized state                   |
| `metadata.macos.hidden`    | boolean | Whether the owning application is hidden          |

An attribute is unavailable if the application or Accessibility does not expose
it. Metadata availability does not grant permission to manage a dialog, panel,
or other window excluded by the normal window-adoption policy.
