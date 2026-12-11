/* Checks an app builds, links and loads libmitsuami: it prints the
   version of mitsuami's C ABI the library carries. */
#include <stdio.h>

#include <mitsuami/mitsuami.h>

int main(void)
{
    printf("mitsuami %s\n", mitsuami_version());
    return 0;
}
