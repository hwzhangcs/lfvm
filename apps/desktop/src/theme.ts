import { type ThemeConfig, theme } from "antd";
import { useSyncExternalStore } from "react";

/**
 * 视觉规范：暮蓝背景与紫罗兰主色。
 * 颜色只在这里定义；自定义样式通过 antd 的 CSS 变量（--ant-*）和 styles.css 中的 --lf-* 引用，
 * 亮色、暗色自动跟随系统。
 */

const neutral = {
  light: {
    bgLayout: "#f3f5fc",
    bgContainer: "#ffffff",
    bgElevated: "#ffffff",
    border: "#e3e3e7",
    borderSecondary: "#ececef",
    fill: "#f1f1f3",
    text: "#17213d",
    textSecondary: "#53617c",
    textTertiary: "#697690",
  },
  dark: {
    bgLayout: "#0d1223",
    bgContainer: "#171e33",
    bgElevated: "#202943",
    border: "#35405b",
    borderSecondary: "#293451",
    fill: "#252e48",
    text: "#ececf0",
    textSecondary: "#a3a3ad",
    textTertiary: "#6f6f79",
  },
};

export function appTheme(dark: boolean): ThemeConfig {
  const PRIMARY = dark ? "#9eabff" : "#5055dd";
  const n = dark ? neutral.dark : neutral.light;
  return {
    algorithm: dark ? theme.darkAlgorithm : theme.defaultAlgorithm,
    token: {
      colorPrimary: PRIMARY,
      colorInfo: PRIMARY,
      colorSuccess: "#2e9d6a",
      colorWarning: "#d4880f",
      colorError: "#d64545",
      colorLink: PRIMARY,
      colorBgLayout: n.bgLayout,
      colorBgContainer: n.bgContainer,
      colorBgElevated: n.bgElevated,
      colorBorder: n.border,
      colorBorderSecondary: n.borderSecondary,
      colorFillTertiary: n.fill,
      colorText: n.text,
      colorTextSecondary: n.textSecondary,
      colorTextTertiary: n.textTertiary,
      colorTextDescription: n.textSecondary,
      colorTextHeading: n.text,
      borderRadius: 9,
      borderRadiusLG: 14,
      borderRadiusSM: 4,
      fontSize: 14,
      fontFamily:
        '-apple-system, BlinkMacSystemFont, "Segoe UI Variable Text", "Segoe UI", "PingFang SC", "Microsoft YaHei UI", "Microsoft YaHei", "Noto Sans CJK SC", "Noto Sans SC", "Helvetica Neue", Arial, sans-serif',
      boxShadow: dark
        ? "0 8px 24px rgba(0,0,0,0.5), 0 0 0 1px rgba(255,255,255,0.06)"
        : "0 8px 24px rgba(20,20,30,0.10), 0 0 0 1px rgba(20,20,30,0.05)",
      boxShadowSecondary: dark
        ? "0 8px 24px rgba(0,0,0,0.5), 0 0 0 1px rgba(255,255,255,0.06)"
        : "0 8px 24px rgba(20,20,30,0.10), 0 0 0 1px rgba(20,20,30,0.05)",
      motionDurationMid: "0.15s",
    },
    components: {
      Layout: { siderBg: "transparent", bodyBg: n.bgLayout },
      Menu: {
        itemBg: "transparent",
        itemHeight: 40,
        itemMarginInline: 8,
        itemMarginBlock: 2,
        itemBorderRadius: 10,
        itemSelectedBg: dark ? "rgba(94,106,210,0.18)" : "rgba(94,106,210,0.10)",
        itemHoverBg: dark ? "rgba(255,255,255,0.05)" : "rgba(0,0,0,0.04)",
        iconSize: 17,
        activeBarBorderWidth: 0,
        collapsedWidth: 64,
      },
      Card: { headerFontSize: 15, headerHeight: 52, paddingLG: 20 },
      Table: {
        headerBg: "transparent",
        headerColor: n.textSecondary,
        headerSplitColor: "transparent",
        headerBorderRadius: 0,
        rowHoverBg: dark ? "rgba(255,255,255,0.03)" : "rgba(0,0,0,0.02)",
        cellPaddingBlockSM: 7,
      },
      Button: { primaryShadow: "none", defaultShadow: "none", dangerShadow: "none", fontWeight: 500 },
      Segmented: { itemSelectedBg: n.bgContainer, trackBg: n.fill },
      Tag: { defaultBg: n.fill },
      Descriptions: { labelColor: n.textSecondary, itemPaddingBottom: 10 },
      Modal: { titleFontSize: 16 },
      Alert: { withDescriptionPadding: "14px 16px" },
    },
  };
}

const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

/** 跟随系统的亮色/暗色设置。 */
export function useSystemDark(): boolean {
  return useSyncExternalStore(
    (cb) => {
      darkQuery.addEventListener("change", cb);
      return () => darkQuery.removeEventListener("change", cb);
    },
    () => darkQuery.matches,
  );
}
