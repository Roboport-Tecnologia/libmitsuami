// mitsuami.hpp's paths: toApiPath and fromApiPath, which the wrapper's path
// forms go through, and the calls that need no instance (mimi::getToolkit).
// Built and run by tests/build-systems.sh; needs no display.
// On Windows a path is UTF-16 and the C API's WTF-8, a lone surrogate kept; on
// Unix a path's bytes pass as they are, UTF-8 or not. Exits 1 if anything
// failed.
#include <cstdio>
#include <mitsuami/mitsuami.hpp>
#include <string>

static int failed = 0;

static void same(const std::string& got, const std::string& want,
                 const char* what) {
  if (got == want) return;
  std::fputs("paths.cpp: ", stderr);
  std::fputs(what, stderr);
  std::fputs(" isn't what it should be\n", stderr);
  failed = 1;
}

int main() {
#if defined(_WIN32)
  // ASCII, é (2 bytes), € (3), an emoji (4: a surrogate pair), a lone
  // surrogate (3, as WTF-8 has it).
  std::wstring utf16 = L"C:\\dir\\caf\u00e9 \u20ac ";
  utf16 += static_cast<wchar_t>(0xD83D);
  utf16 += static_cast<wchar_t>(0xDE00);
  utf16 += L" ";
  utf16 += static_cast<wchar_t>(0xD800);
  std::string api = mimi::toApiPath(std::filesystem::path(utf16));
  same(api, "C:\\dir\\caf\xc3\xa9 \xe2\x82\xac \xf0\x9f\x98\x80 \xed\xa0\x80",
       "UTF-16 as WTF-8");
  if (mimi::fromApiPath(api.c_str()).native() != utf16) {
    std::fputs("paths.cpp: WTF-8 doesn't come back as the same UTF-16\n",
               stderr);
    failed = 1;
  }
#else
  // Not UTF-8: a path's bytes, both ways.
  std::string bytes = "/tmp/\xff\xfe caf\xc3\xa9";
  same(mimi::toApiPath(std::filesystem::path(bytes)), bytes, "a path's bytes");
  same(mimi::fromApiPath(bytes.c_str()).native(), bytes,
       "the API's bytes as a path");
#endif
  if (!mimi::fromApiPath(nullptr).empty()) {
    std::fputs("paths.cpp: NULL isn't an empty path\n", stderr);
    failed = 1;
  }
  // The calls that take nothing give what the C calls do, an enum as its
  // enum class.
  if (mimi::getToolkit() != static_cast<mimi::Toolkit>(mimiGetToolkit()) ||
      mimi::getToolkit() == mimi::Toolkit{}) {
    std::fputs("paths.cpp: mimi::getToolkit() isn't the library's toolkit\n",
               stderr);
    failed = 1;
  }
  if (mimi::getApiVersion() != mimiGetApiVersion()) {
    std::fputs("paths.cpp: mimi::getApiVersion() isn't the library's\n",
               stderr);
    failed = 1;
  }
  return failed;
}
