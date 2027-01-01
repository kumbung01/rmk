/* nice!nano UF2 bootloader 0.6.0, INFO_UF2.TXT: SoftDevice: not found.
 * Preserve the MBR at 0x0000..0x1000 and its first 8 RAM bytes.
 * End the application before RMK storage at 0xA0000. This also leaves
 * the upper flash bootloader, MBR parameters and settings untouched.
 * Do not use this layout with an installed SoftDevice.
 */
MEMORY
{
  FLASH : ORIGIN = 0x00001000, LENGTH = 0x9F000
  RAM   : ORIGIN = 0x20000008, LENGTH = 256K - 8
}
