# ldnadv.ko for the RG SP's kernel: Allwinner's H616 (sun50iw9) Linux 4.9.170, arm64.
#
# Build against that kernel's source (orangepi-xunlong/linux-orangepi, branch
# orange-pi-4.9-sun50iw9), configured with the device's /proc/config.gz and prepared
# (make ARCH=arm64 olddefconfig modules_prepare), with Linaro GCC 5.3, which built it:
#   make KDIR=<kernel source> CROSS_COMPILE=<linaro>/bin/aarch64-linux-gnu-
# Module.symvers here carries the symbol versions the device's own 8821cs.ko records, so the
# module loads without forcing.
obj-m := ldnadv.o
ccflags-y := -I$(KDIR)/net/wireless
KDIR ?= /lib/modules/$(shell uname -r)/build
KBUILD_EXTRA_SYMBOLS := $(CURDIR)/Module.symvers.device

all:
	$(MAKE) -C $(KDIR) M=$(CURDIR) ARCH=arm64 CROSS_COMPILE=$(CROSS_COMPILE) \
		KBUILD_EXTRA_SYMBOLS=$(KBUILD_EXTRA_SYMBOLS) modules

clean:
	$(MAKE) -C $(KDIR) M=$(CURDIR) ARCH=arm64 clean
