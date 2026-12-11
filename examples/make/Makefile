# An installed libmitsuami through pkg-config (PKG_CONFIG_PATH=<its
# prefix>/lib/pkgconfig if it isn't a system one).
CFLAGS += $(shell pkg-config --cflags mitsuami)
LDLIBS += $(shell pkg-config --libs mitsuami)

hello: ../hello/hello.c
	$(CC) $(CFLAGS) -o $@ $< $(LDFLAGS) $(LDLIBS)

clean:
	rm -f hello
