/* nRF54LM20A application core, Secure, without a bootloader. */
MEMORY
{
    FLASH : ORIGIN = 0x00000000, LENGTH = 2036K
    RAM   : ORIGIN = 0x20000060, LENGTH = 511K - 0x60
}
