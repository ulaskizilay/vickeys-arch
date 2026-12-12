// SPDX-License-Identifier: GPL-2.0-only
/*
 * vickeys_wmi.c - Independent HP Victus / OMEN 4-zone RGB WMI bridge.
 *
 * Exposes /sys/class/vickeys/kbd_rgb/{fourzone,brightness,board} without
 * conflicting with the stock hp-wmi platform driver.
 */

#define pr_fmt(fmt) KBUILD_MODNAME ": " fmt

#include <linux/acpi.h>
#include <linux/ctype.h>
#include <linux/device.h>
#include <linux/dmi.h>
#include <linux/init.h>
#include <linux/kernel.h>
#include <linux/module.h>
#include <linux/mutex.h>
#include <linux/slab.h>
#include <linux/sysfs.h>
#include <linux/version.h>
#include <linux/wmi.h>
#if LINUX_VERSION_CODE >= KERNEL_VERSION(6, 12, 0)
#include <linux/hex.h>
#endif

#define HPWMI_BIOS_GUID "5FB7F034-2C63-45E9-BE91-3D44E2C707E4"
#define HPWMI_SIGNATURE 0x55434553U /* "SECU" */
#define HPWMI_FOURZONE_QUERY 0x20009U

#define HPWMI_FOURZONE_GET_COLOR 0x02U
#define HPWMI_FOURZONE_SET_COLOR 0x03U
#define HPWMI_FOURZONE_GET_BRIGHTNESS 0x04U
#define HPWMI_FOURZONE_SET_BRIGHTNESS 0x05U
#define HPWMI_FOURZONE_LIGHTING_ON 228U
#define HPWMI_FOURZONE_LIGHTING_OFF 100U
#define HPWMI_FOURZONE_DATA_SIZE 128U
#define HPWMI_ZONE_OFFSET 25U
#define VICKEYS_ZONE_BYTES 12U

struct hp_bios_args {
	u32 signature;
	u32 command;
	u32 commandtype;
	u32 datasize;
	u8 data[HPWMI_FOURZONE_DATA_SIZE];
} __packed;

struct hp_bios_return {
	u32 sigpass;
	u32 return_code;
	u8 data[HPWMI_FOURZONE_DATA_SIZE];
} __packed;

static DEFINE_MUTEX(vickeys_lock);
static struct class *vickeys_class;
static struct device *vickeys_dev;
static u8 cached_zones[VICKEYS_ZONE_BYTES];
static u8 cached_brightness = 255;

static int vickeys_wmi_call(u32 commandtype, u8 *in_buf, size_t in_len,
			    u8 *out_buf, size_t out_len)
{
	struct hp_bios_args *args;
	struct acpi_buffer input;
	struct acpi_buffer output = { ACPI_ALLOCATE_BUFFER, NULL };
	union acpi_object *obj;
	struct hp_bios_return *ret_hdr;
	acpi_status status;
	int err = 0;

	args = kzalloc(sizeof(*args), GFP_KERNEL);
	if (!args)
		return -ENOMEM;

	args->signature = HPWMI_SIGNATURE;
	args->command = HPWMI_FOURZONE_QUERY;
	args->commandtype = commandtype;
	args->datasize = HPWMI_FOURZONE_DATA_SIZE;

	if (in_buf && in_len > 0) {
		size_t copy_len = min_t(size_t, in_len, HPWMI_FOURZONE_DATA_SIZE);
		memcpy(args->data, in_buf, copy_len);
	}

	input.length = sizeof(*args);
	input.pointer = args;

	status = wmi_evaluate_method(HPWMI_BIOS_GUID, 0, 0x03, &input, &output);
	if (ACPI_FAILURE(status)) {
		err = -EIO;
		goto out_free;
	}

	obj = output.pointer;
	if (!obj || obj->type != ACPI_TYPE_BUFFER ||
	    obj->buffer.length < sizeof(u32) * 2) {
		err = -EINVAL;
		goto out_free;
	}

	ret_hdr = (struct hp_bios_return *)obj->buffer.pointer;
	if (ret_hdr->return_code != 0) {
		err = -EIO;
		goto out_free;
	}

	if (out_buf && out_len > 0) {
		size_t avail = obj->buffer.length - sizeof(u32) * 2;
		size_t copy_len = min_t(size_t, out_len, avail);
		memcpy(out_buf, ret_hdr->data, copy_len);
	}

out_free:
	kfree(output.pointer);
	kfree(args);
	return err;
}

static int vickeys_hw_write_zones(const u8 zones[VICKEYS_ZONE_BYTES])
{
	u8 state[HPWMI_FOURZONE_DATA_SIZE];
	int err;

	memset(state, 0, sizeof(state));
	err = vickeys_wmi_call(HPWMI_FOURZONE_GET_COLOR, state, sizeof(state),
			       state, sizeof(state));
	if (err)
		return err;

	memcpy(state + HPWMI_ZONE_OFFSET, zones, VICKEYS_ZONE_BYTES);

	err = vickeys_wmi_call(HPWMI_FOURZONE_SET_COLOR, state, sizeof(state),
			       state, sizeof(state));
	if (!err)
		memcpy(cached_zones, zones, VICKEYS_ZONE_BYTES);

	return err;
}

static int vickeys_hw_read_zones(u8 zones[VICKEYS_ZONE_BYTES])
{
	u8 resp[HPWMI_FOURZONE_DATA_SIZE];
	int err;

	memset(resp, 0, sizeof(resp));
	err = vickeys_wmi_call(HPWMI_FOURZONE_GET_COLOR, NULL, 0, resp,
			       sizeof(resp));
	if (err)
		return err;

	memcpy(zones, resp + HPWMI_ZONE_OFFSET, VICKEYS_ZONE_BYTES);
	memcpy(cached_zones, zones, VICKEYS_ZONE_BYTES);
	return 0;
}

static ssize_t fourzone_show(struct device *dev, struct device_attribute *attr,
			     char *buf)
{
	u8 zones[VICKEYS_ZONE_BYTES];
	int err;

	mutex_lock(&vickeys_lock);
	err = vickeys_hw_read_zones(zones);
	if (err)
		memcpy(zones, cached_zones, VICKEYS_ZONE_BYTES);
	mutex_unlock(&vickeys_lock);

	return sysfs_emit(buf, "%12phN\n", zones);
}

static ssize_t fourzone_store(struct device *dev, struct device_attribute *attr,
			      const char *buf, size_t count)
{
	u8 zones[VICKEYS_ZONE_BYTES];
	char clean[24];
	size_t len = count;
	int err;

	while (len > 0 && isspace((unsigned char)buf[len - 1]))
		len--;

	if (len != 24)
		return -EINVAL;

	memcpy(clean, buf, 24);
	if (hex2bin(zones, clean, VICKEYS_ZONE_BYTES) < 0)
		return -EINVAL;

	mutex_lock(&vickeys_lock);
	err = vickeys_hw_write_zones(zones);
	mutex_unlock(&vickeys_lock);

	return err ? err : count;
}
static DEVICE_ATTR_RW(fourzone);

static ssize_t brightness_show(struct device *dev,
			       struct device_attribute *attr, char *buf)
{
	u8 val;

	mutex_lock(&vickeys_lock);
	val = cached_brightness;
	mutex_unlock(&vickeys_lock);

	return sysfs_emit(buf, "%u\n", val);
}

static ssize_t brightness_store(struct device *dev,
				struct device_attribute *attr, const char *buf,
				size_t count)
{
	u8 val;
	u8 payload[HPWMI_FOURZONE_DATA_SIZE];
	int err;

	err = kstrtou8(buf, 10, &val);
	if (err)
		return err;

	memset(payload, 0, sizeof(payload));
	payload[0] = val;

	mutex_lock(&vickeys_lock);
	err = vickeys_wmi_call(HPWMI_FOURZONE_SET_BRIGHTNESS, payload,
			       sizeof(payload), NULL, 0);
	if (!err)
		cached_brightness = val;
	mutex_unlock(&vickeys_lock);

	return err ? err : count;
}
static DEVICE_ATTR_RW(brightness);

static ssize_t board_show(struct device *dev, struct device_attribute *attr,
			  char *buf)
{
	const char *board = dmi_get_system_info(DMI_BOARD_NAME);
	const char *product = dmi_get_system_info(DMI_PRODUCT_NAME);

	return sysfs_emit(buf, "%s (%s)\n",
			  product ? product : "unknown",
			  board ? board : "unknown");
}
static DEVICE_ATTR_RO(board);

static struct attribute *vickeys_attrs[] = {
	&dev_attr_fourzone.attr,
	&dev_attr_brightness.attr,
	&dev_attr_board.attr,
	NULL,
};
ATTRIBUTE_GROUPS(vickeys);

static int vickeys_hw_set_lighting_power(bool enabled)
{
	u8 state[HPWMI_FOURZONE_DATA_SIZE];

	memset(state, 0, sizeof(state));
	state[0] = enabled ? HPWMI_FOURZONE_LIGHTING_ON : HPWMI_FOURZONE_LIGHTING_OFF;
	return vickeys_wmi_call(HPWMI_FOURZONE_SET_BRIGHTNESS, state,
				sizeof(state), state, sizeof(state));
}

static int __init vickeys_wmi_init(void)
{
	if (!wmi_has_guid(HPWMI_BIOS_GUID)) {
		pr_err("HP WMI BIOS GUID not found on this system\n");
		return -ENODEV;
	}

#if LINUX_VERSION_CODE >= KERNEL_VERSION(6, 4, 0)
	vickeys_class = class_create("vickeys");
#else
	vickeys_class = class_create(THIS_MODULE, "vickeys");
#endif
	if (IS_ERR(vickeys_class))
		return PTR_ERR(vickeys_class);

	vickeys_dev = device_create_with_groups(vickeys_class, NULL, 0, NULL,
						vickeys_groups, "kbd_rgb");
	if (IS_ERR(vickeys_dev)) {
		int err = PTR_ERR(vickeys_dev);
		class_destroy(vickeys_class);
		return err;
	}

	vickeys_hw_set_lighting_power(true);
	pr_info("registered /sys/class/vickeys/kbd_rgb\n");
	return 0;
}

static void __exit vickeys_wmi_exit(void)
{
	device_destroy(vickeys_class, 0);
	class_destroy(vickeys_class);
	pr_info("unregistered vickeys_wmi\n");
}

module_init(vickeys_wmi_init);
module_exit(vickeys_wmi_exit);

MODULE_AUTHOR("Ulas Kizilay <ulaskzlay@gmail.com>");
MODULE_DESCRIPTION("HP Victus / OMEN 4-zone RGB WMI sysfs bridge for vickeys-arch");
MODULE_LICENSE("GPL");
MODULE_ALIAS("wmi:" HPWMI_BIOS_GUID);
