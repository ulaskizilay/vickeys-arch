obj-m += vickeys_wmi.o

KDIR ?= /lib/modules/$(shell uname -r)/build
PWD := $(shell pwd)

# CachyOS kernels are built with Clang/LLVM; stock Arch kernels use GCC.
# Auto-detect CONFIG_CC_IS_CLANG=y from the target kernel config unless LLVM is set.
ifeq ($(origin LLVM), undefined)
  ifneq ($(shell grep -qs '^CONFIG_CC_IS_CLANG=y' $(KDIR)/.config && echo 1),)
    LLVM := 1
  endif
endif

MAKE_ARGS := $(if $(LLVM),LLVM=$(LLVM),)

all:
	$(MAKE) $(MAKE_ARGS) -C $(KDIR) M=$(PWD) modules

clean:
	$(MAKE) $(MAKE_ARGS) -C $(KDIR) M=$(PWD) clean
