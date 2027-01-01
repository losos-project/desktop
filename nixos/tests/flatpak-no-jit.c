/* `app refused PROGRAM…` starts a program that gets no memory for machine
 * code, as in Flatpak's sandbox, `app allowed PROGRAM…` one that does, and
 * `app lua` is an app with LuaJIT as a library (flatpak-no-jit.nix). */
#include <lauxlib.h>
#include <lua.h>
#include <lualib.h>
#include <stdio.h>
#include <string.h>
#include <sys/prctl.h>
#include <unistd.h>

static int lua(void) {
  lua_State *state = luaL_newstate();

  luaL_openlibs(state);
  if (luaL_dostring(state, "local s = 0 for i = 0, 99999 do s = s + i % 7 end "
                           "print(jit.status() and true or false, s)"))
    fprintf(stderr, "%s\n", lua_tostring(state, -1));
  lua_close(state);
  return 0;
}

int main(int argc, char **argv) {
  if (argc < 3)
    return lua();
  /* PR_SET_MDWE and PR_MDWE_REFUSE_EXEC_GAIN, newer than some headers. */
  if (!strcmp(argv[1], "refused") && prctl(65, 1L, 0L, 0L, 0L)) {
    perror("PR_SET_MDWE");
    return 1;
  }
  execv(argv[2], argv + 2);
  perror(argv[2]);
  return 127;
}
