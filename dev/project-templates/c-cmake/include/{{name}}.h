#ifndef {{NAME_UPPER}}_H
#define {{NAME_UPPER}}_H

#ifdef __cplusplus
extern "C" {
#endif

#define {{NAME_UPPER}}_VERSION "{{version}}"

const char *
{{name}}_hello(void);

const char *
{{name}}_version(void);

#ifdef __cplusplus
}
#endif

#endif /* {{NAME_UPPER}}_H */