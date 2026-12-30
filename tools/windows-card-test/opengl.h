/* The window drawn with OpenGL: a triangle that turns. */

static void
opengl(HWND window)
{
   const PIXELFORMATDESCRIPTOR wanted = {
      .nSize = sizeof(wanted),
      .nVersion = 1,
      .dwFlags =
         PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
      .iPixelType = PFD_TYPE_RGBA,
      .cColorBits = 32,
      .cDepthBits = 24,
   };
   HDC surface = GetDC(window);
   SetPixelFormat(surface, ChoosePixelFormat(surface, &wanted), &wanted);
   HGLRC context = wglCreateContext(surface);
   must(window, "the context",
        context && wglMakeCurrent(surface, context) ? S_OK : E_FAIL);
   name(window, "OpenGL", (const char *)glGetString(GL_RENDERER));

   for (unsigned frame = 0; goes_on(); frame++) {
      glClearColor(background[0], background[1], background[2], 1);
      glClear(GL_COLOR_BUFFER_BIT);
      glLoadIdentity();
      glRotatef(frame * 2.f, 0, 0, 1);
      glBegin(GL_TRIANGLES);
      glColor3f(1, 0, 0);
      glVertex2f(-.7f, -.6f);
      glColor3f(0, 1, 0);
      glVertex2f(.7f, -.6f);
      glColor3f(0, 0, 1);
      glVertex2f(0, .8f);
      glEnd();
      SwapBuffers(surface);
      must_be_blue(window);
      Sleep(15);
   }
}
