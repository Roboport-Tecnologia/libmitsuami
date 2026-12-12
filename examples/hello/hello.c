/* Checks an app builds, links and loads libmitsuami: it prints the version
   of the C API the library has and the extensions it holds, one a line. */
#include <stdio.h>
#include <stdlib.h>

#include <mitsuami/mitsuami.h>

int main(void)
{
    MimiVersion version = mimiGetApiVersion();
    printf("mitsuami %u.%u.%u\n", (unsigned)MIMI_VERSION_MAJOR(version), (unsigned)MIMI_VERSION_MINOR(version),
           (unsigned)MIMI_VERSION_PATCH(version));

    /* The two-call idiom: the count, then the array. */
    uint32_t count = 0;
    if (MIMI_FAILED(mimiEnumerateInstanceExtensionProperties(0, &count, NULL)))
        return 1;
    MimiExtensionProperties *extensions = calloc(count ? count : 1, sizeof *extensions);
    if (!extensions)
        return 1;
    for (uint32_t i = 0; i < count; i++)
        extensions[i].type = MIMI_TYPE_EXTENSION_PROPERTIES;
    if (MIMI_FAILED(mimiEnumerateInstanceExtensionProperties(count, &count, extensions))) {
        free(extensions);
        return 1;
    }
    for (uint32_t i = 0; i < count; i++)
        printf("%s %u\n", extensions[i].extensionName, (unsigned)extensions[i].extensionVersion);
    free(extensions);
    return 0;
}
