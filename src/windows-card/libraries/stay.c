// A library with this in it stays in a program that lets go of it: a thread
// of the program still calls into it when it ends, to free what the library
// had kept for that thread.
#include <windows.h>

__attribute__((constructor)) static void
stay(void)
{
   HMODULE library;

   GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                      GET_MODULE_HANDLE_EX_FLAG_PIN,
                      (LPCWSTR)(void *)stay, &library);
}
