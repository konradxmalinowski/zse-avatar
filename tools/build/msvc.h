/* espeak-ng's headers use this GCC extension, which newer Visual Studio versions reject. Included into every C file by
   the CL environment variable, see package.mjs and ci.yml. */
#ifndef __has_include_next
#define __has_include_next(x) 0
#endif
