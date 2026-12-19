// SPDX-License-Identifier: GPL-2.0
/*
 * ldnadv: sends Switch Local's LDN advertisements as a Switch sends them, and hears a Switch's.
 *
 * A Switch only takes an LDN advertisement whose BSSID is broadcast. The RG SP's kernel (4.9)
 * lets an access point send a vendor action frame only under its own address as the BSSID
 * (cfg80211_mlme_mgmt_tx), so this module hands the frame straight to the Wi-Fi driver's own
 * transmit operation instead.
 *
 * Writing to /sys/module/ldnadv/parameters/frame sends one frame. The text is hex: the
 * frequency in MHz as 4 bytes, little-endian, then the whole 802.11 frame. Only vendor action
 * frames carrying Nintendo's OUI (00:22:aa) are taken, and only on the interface the `ifname`
 * parameter names (wlan1 by default).
 *
 * Hearing: the 8821cs driver hands every category-127 action frame to its Wi-Fi Direct handler,
 * which drops a Switch's advertisements. Writing the address of the driver's action table
 * (OnAction_tbl, from /proc/kallsyms) to the `hear` parameter puts a handler of this module's in
 * that entry, which keeps each Nintendo-OUI frame (8 at most, the oldest dropped) and then calls
 * the driver's own. Each read of `heard` takes the oldest kept frame, as hex (empty when there
 * is none). Writing 0 to `hear` puts the driver's handler back, as unloading does.
 *
 * It imports only what the stock Wi-Fi module (8821cs) does, so it loads with the symbol
 * versions that module carries. Writes to a parameter are serialized by the kernel's parameter
 * lock, so the one buffer is safe.
 */
#include <linux/module.h>
#include <linux/moduleparam.h>
#include <linux/netdevice.h>
#include <net/cfg80211.h>
#include <linux/spinlock.h>
#include <linux/delay.h>
#include <linux/atomic.h>
#include <asm/memory.h>
#include "core.h" /* net/wireless/core.h: the registered device, which holds the driver's ops */

static char *ifname = "wlan1";
module_param(ifname, charp, 0444);
MODULE_PARM_DESC(ifname, "the room's access-point interface");

#define MAX_FRAME 1600
static u8 buf[4 + MAX_FRAME];
static const u8 ldn_head[] = { 0x7f, 0x00, 0x22, 0xaa };

static int nibble(char c)
{
	if (c >= '0' && c <= '9')
		return c - '0';
	if (c >= 'a' && c <= 'f')
		return c - 'a' + 10;
	if (c >= 'A' && c <= 'F')
		return c - 'A' + 10;
	return -1;
}

static int send_frame(const char *text, const struct kernel_param *kp)
{
	struct cfg80211_mgmt_tx_params params = { 0 };
	struct cfg80211_registered_device *rdev;
	struct wireless_dev *wdev;
	struct net_device *dev;
	size_t len = 0;
	u64 cookie = 0;
	u32 freq;
	int err;

	while (text[0] && text[0] != '\n' && text[1]) {
		int hi = nibble(text[0]), lo = nibble(text[1]);

		if (hi < 0 || lo < 0 || len == sizeof(buf))
			return -EINVAL;
		buf[len++] = hi << 4 | lo;
		text += 2;
	}
	/* an action frame carrying an LDN advertisement, nothing else */
	if (len < 4 + 24 + sizeof(ldn_head) || buf[4] != 0xd0 ||
	    memcmp(buf + 4 + 24, ldn_head, sizeof(ldn_head)) != 0)
		return -EINVAL;
	freq = buf[0] | buf[1] << 8 | buf[2] << 16 | (u32)buf[3] << 24;

	dev = dev_get_by_name(&init_net, ifname);
	if (!dev)
		return -ENODEV;
	wdev = dev->ieee80211_ptr;
	err = -EOPNOTSUPP;
	if (wdev && wdev->wiphy) {
		rdev = wiphy_to_rdev(wdev->wiphy);
		params.chan = ieee80211_get_channel(wdev->wiphy, freq);
		params.buf = buf + 4;
		params.len = len - 4;
		params.dont_wait_for_ack = true;
		if (!params.chan)
			err = -EINVAL;
		else if (rdev->ops && rdev->ops->mgmt_tx)
			err = rdev->ops->mgmt_tx(wdev->wiphy, wdev, &params, &cookie);
	}
	dev_put(dev);
	return err;
}

static const struct kernel_param_ops frame_ops = {
	.set = send_frame,
};
module_param_cb(frame, &frame_ops, NULL, 0200);
MODULE_PARM_DESC(frame, "write one advertisement (hex: frequency, then the frame) to send it");

/* An entry of 8821cs's action table: the category, its name and its handler. */
struct action_handler {
	unsigned int num;
	char *str;
	unsigned int (*func)(void *padapter, void *precv_frame);
};

#define ACTION_ENTRIES 13
/* recv_frame.u.hdr.rx_data and rx_tail in the device's 8821cs build */
#define RX_DATA 192
#define RX_TAIL 200
#define HEARD_FRAMES 8
#define HEARD_MAX 1600

static struct action_handler *hooked;
static unsigned int (*driver_handler)(void *, void *);
static unsigned long table;
static DEFINE_SPINLOCK(heard_lock);
static struct {
	u16 len;
	u8 data[HEARD_MAX];
} heard[HEARD_FRAMES];
static unsigned int heard_first, heard_count;
/* calls of the handler under way, waited for before the driver's is put back */
static atomic_t hearing = ATOMIC_INIT(0);

static unsigned int hear_frame(void *padapter, void *precv_frame)
{
	u8 *data = *(u8 **)((u8 *)precv_frame + RX_DATA);
	u8 *tail = *(u8 **)((u8 *)precv_frame + RX_TAIL);
	long len = tail - data;
	unsigned long flags;
	unsigned int ret;

	atomic_inc(&hearing);
	if (data && len >= 24 + (long)sizeof(ldn_head) && len <= HEARD_MAX &&
	    memcmp(data + 24, ldn_head, sizeof(ldn_head)) == 0) {
		unsigned int at;

		spin_lock_irqsave(&heard_lock, flags);
		if (heard_count == HEARD_FRAMES) {
			heard_first = (heard_first + 1) % HEARD_FRAMES;
			heard_count--;
		}
		at = (heard_first + heard_count++) % HEARD_FRAMES;
		heard[at].len = len;
		memcpy(heard[at].data, data, len);
		spin_unlock_irqrestore(&heard_lock, flags);
	}
	ret = driver_handler(padapter, precv_frame);
	atomic_dec(&hearing);
	return ret;
}

static bool in_modules(unsigned long addr, size_t len)
{
	return addr >= MODULES_VADDR && addr + len <= MODULES_END && addr + len > addr;
}

static void unhook(void)
{
	if (!hooked)
		return;
	WRITE_ONCE(hooked->func, driver_handler);
	hooked = NULL;
	/* a call that read the old entry may not have counted itself yet */
	msleep(20);
	while (atomic_read(&hearing))
		msleep(1);
}

static int set_hear(const char *text, const struct kernel_param *kp)
{
	struct action_handler *t;
	unsigned long addr = 0, flags;
	int i, digits = 0;

	/* hex, with or without 0x: kstrtoul has no symbol version this module could load with */
	if (text[0] == '0' && (text[1] == 'x' || text[1] == 'X'))
		text += 2;
	for (; *text && *text != '\n'; text++, digits++) {
		int d = nibble(*text);

		if (d < 0 || digits == 16)
			return -EINVAL;
		addr = addr << 4 | d;
	}
	unhook();
	table = 0;
	if (!addr)
		return 0;
	/* the driver's table lies among the modules, 8-byte aligned */
	if ((addr & 7) || !in_modules(addr, ACTION_ENTRIES * sizeof(*t)))
		return -EINVAL;
	t = (struct action_handler *)addr;
	for (i = 0; i < ACTION_ENTRIES; i++) {
		if (t[i].num != 0x7f || !t[i].func || !t[i].str ||
		    !in_modules((unsigned long)t[i].str, 11) || strcmp(t[i].str, "ACTION_P2P"))
			continue;
		spin_lock_irqsave(&heard_lock, flags);
		heard_first = heard_count = 0;
		spin_unlock_irqrestore(&heard_lock, flags);
		driver_handler = t[i].func;
		hooked = &t[i];
		table = addr;
		smp_wmb();
		WRITE_ONCE(hooked->func, hear_frame);
		return 0;
	}
	return -ENOENT;
}

static const char hex_digit[] = "0123456789abcdef";

static int get_hear(char *buf, const struct kernel_param *kp)
{
	int n = 0, shift;

	buf[n++] = '0';
	buf[n++] = 'x';
	for (shift = 60; shift >= 0; shift -= 4)
		buf[n++] = hex_digit[(table >> shift) & 15];
	buf[n++] = '\n';
	return n;
}

static const struct kernel_param_ops hear_ops = {
	.set = set_hear,
	.get = get_hear,
};
module_param_cb(hear, &hear_ops, NULL, 0600);
MODULE_PARM_DESC(hear, "8821cs's OnAction_tbl, to hear advertisements through; 0 to stop");

static int get_heard(char *buf, const struct kernel_param *kp)
{
	static u8 frame[HEARD_MAX];
	unsigned int len = 0, i;
	unsigned long flags;
	int n = 0;

	spin_lock_irqsave(&heard_lock, flags);
	if (heard_count) {
		len = heard[heard_first].len;
		memcpy(frame, heard[heard_first].data, len);
		heard_first = (heard_first + 1) % HEARD_FRAMES;
		heard_count--;
	}
	spin_unlock_irqrestore(&heard_lock, flags);
	/* two hex digits a byte, and the newline, fit a page */
	for (i = 0; i < len && n < PAGE_SIZE - 3; i++) {
		buf[n++] = hex_digit[frame[i] >> 4];
		buf[n++] = hex_digit[frame[i] & 15];
	}
	buf[n++] = '\n';
	return n;
}

static const struct kernel_param_ops heard_ops = {
	.get = get_heard,
};
module_param_cb(heard, &heard_ops, NULL, 0400);
MODULE_PARM_DESC(heard, "the oldest advertisement heard, as hex, taken by reading it");

static void __exit ldnadv_exit(void)
{
	unhook();
}
module_exit(ldnadv_exit);

MODULE_LICENSE("GPL");
MODULE_DESCRIPTION("Sends LDN advertisements under a broadcast BSSID, and hears a Switch's");
