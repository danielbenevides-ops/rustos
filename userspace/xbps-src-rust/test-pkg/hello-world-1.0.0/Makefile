CC = gcc
CFLAGS = -Wall -Wextra -O2
PREFIX = /usr
DESTDIR =

hello: hello.c
	$(CC) $(CFLAGS) -o hello hello.c

install: hello
	install -d $(DESTDIR)$(PREFIX)/bin
	install -m 755 hello $(DESTDIR)$(PREFIX)/bin/hello

clean:
	rm -f hello

.PHONY: install clean