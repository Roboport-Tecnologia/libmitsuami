/* Checks an app builds, links and loads libmitsuami: it prints the version
   of the C API the library has, the toolkit it runs on, and the extensions
   it holds, one a line. */
#include <mitsuami/mitsuami.h>
#include <stdio.h>
#include <stdlib.h>

int main(void) {
  MimiVersion version = mimiGetApiVersion();
  printf("mitsuami %u.%u.%u\n", (unsigned)MIMI_VERSION_MAJOR(version),
         (unsigned)MIMI_VERSION_MINOR(version),
         (unsigned)MIMI_VERSION_PATCH(version));

  /* The toolkit it runs on: fixed when the library was built, or chosen as
     the app starts in a gtk-kde or win32-fallback library. Its *_native
     extension is the one listed below for it. */
  const char* toolkit = "unknown";
  switch (mimiGetToolkit()) {
    case MIMI_TOOLKIT_APPKIT:
      toolkit = "appkit";
      break;
    case MIMI_TOOLKIT_WINUI:
      toolkit = "winui";
      break;
    case MIMI_TOOLKIT_GTK:
      toolkit = "gtk";
      break;
    case MIMI_TOOLKIT_QT:
      toolkit = "qt";
      break;
    case MIMI_TOOLKIT_WIN32:
      toolkit = "win32";
      break;
    default:
      break;
  }
  printf("toolkit %s\n", toolkit);

  /* The two-call idiom: the count, then the array. */
  uint32_t count = 0;
  if (MIMI_FAILED(mimiEnumerateInstanceExtensionProperties(0, &count, NULL)))
    return 1;
  MimiExtensionProperties* extensions =
      calloc(count ? count : 1, sizeof *extensions);
  if (!extensions) return 1;
  for (uint32_t i = 0; i < count; i++)
    extensions[i].type = MIMI_TYPE_EXTENSION_PROPERTIES;
  uint32_t capacity = count;
  if (MIMI_FAILED(mimiEnumerateInstanceExtensionProperties(capacity, &count,
                                                           extensions))) {
    free(extensions);
    return 1;
  }
  /* It writes no more than it was given room for. */
  if (count > capacity) count = capacity;
  for (uint32_t i = 0; i < count; i++)
    printf("%s %u\n", extensions[i].extensionName,
           (unsigned)extensions[i].extensionVersion);
  free(extensions);
  return 0;
}
