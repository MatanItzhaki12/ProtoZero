// SPDX-License-Identifier: GPL-2.0
/*
 * ldnadv: sends Switch Local's LDN advertisements as a Switch sends them.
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
 * It imports only what the stock Wi-Fi module (8821cs) does, so it loads with the symbol
 * versions that module carries. Writes to a parameter are serialized by the kernel's parameter
 * lock, so the one buffer is safe.
 */
#include <linux/module.h>
#include <linux/moduleparam.h>
#include <linux/netdevice.h>
#include <net/cfg80211.h>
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

MODULE_LICENSE("GPL");
MODULE_DESCRIPTION("Sends LDN advertisements under a broadcast BSSID");
