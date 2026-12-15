// The component gallery, `/dev/components` (SPEC-EDT-010 FR-35): every base component of
// packages/ui in its states, in the current theme, with a theme switch. Development and
// test-hooks builds only.

import {
  AlertDialog,
  Button,
  Dialog,
  DialogActions,
  DialogTrigger,
  IconButton,
  Menu,
  MenuItem,
  MenuSection,
  MenuSeparator,
  MenuTrigger,
  Modal,
  NumberField,
  PanelLeft,
  PanelRight,
  Popover,
  Select,
  SelectItem,
  Slider,
  SubmenuTrigger,
  Tab,
  TabList,
  TabPanel,
  Tabs,
  TOAST_TIMEOUT_MS,
  toastQueue,
  ToggleButton,
  Trash2,
} from "@chromavel/ui";
import { type ReactNode, useState } from "react";
import { useStore } from "zustand";

import { useServices } from "../app/services";
import { useScreen } from "../app/useScreen";
import { parseTheme } from "../stores/theme";
import styles from "./GalleryRoute.module.css";
import { t } from "./messages";

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section className={styles.section} aria-labelledby={id}>
      <h2 id={id} className={styles.sectionTitle}>
        {title}
      </h2>
      <div className={styles.row}>{children}</div>
    </section>
  );
}

export function GalleryRoute() {
  const title = t("gallery.title");
  const heading = useScreen(title);
  const { theme } = useServices();
  const choice = useStore(theme, (state) => state.theme);
  const [alertOpen, setAlertOpen] = useState(false);
  const tabs = ["layers", "assets", "templates"] as const;

  return (
    <main className={styles.page}>
      <header className={styles.top}>
        <h1 ref={heading} tabIndex={-1} className={styles.title}>
          {title}
        </h1>
        <Select
          label={t("gallery.theme")}
          placeholder={t("gallery.theme")}
          value={choice}
          onChange={(key) => {
            theme.getState().setTheme(parseTheme(typeof key === "string" ? key : null));
          }}
        >
          <SelectItem id="system">{t("gallery.theme.system")}</SelectItem>
          <SelectItem id="light">{t("gallery.theme.light")}</SelectItem>
          <SelectItem id="dark">{t("gallery.theme.dark")}</SelectItem>
        </Select>
      </header>
      <p className={styles.intro}>{t("gallery.intro")}</p>

      <Section id="gallery-buttons" title={t("gallery.buttons")}>
        <Button variant="primary">{t("gallery.primary")}</Button>
        <Button>{t("gallery.secondary")}</Button>
        <Button variant="quiet">{t("gallery.quiet")}</Button>
        <Button variant="primary" isDisabled>
          {t("gallery.disabled")}
        </Button>
        <Button isDisabled>{t("gallery.disabled")}</Button>
        <IconButton label={t("gallery.delete")} icon={Trash2} />
        <IconButton label={t("gallery.delete")} icon={Trash2} isDisabled />
      </Section>

      <Section id="gallery-toggles" title={t("gallery.toggles")}>
        <ToggleButton label={t("gallery.snap")} />
        <ToggleButton label={t("gallery.snap")} defaultSelected />
        <ToggleButton label={t("gallery.snap")} isDisabled />
        <ToggleButton label={t("gallery.layersPanel")} icon={PanelLeft} defaultSelected />
        <ToggleButton label={t("gallery.propertiesPanel")} icon={PanelRight} />
      </Section>

      <Section id="gallery-menus" title={t("gallery.menus")}>
        <MenuTrigger>
          <Button>{t("gallery.menu.open")}</Button>
          <Menu>
            <MenuItem id="zoomIn" shortcut="Ctrl+=">
              {t("gallery.menu.zoomIn")}
            </MenuItem>
            <MenuItem id="zoomOut" shortcut="Ctrl+-">
              {t("gallery.menu.zoomOut")}
            </MenuItem>
            <MenuItem id="rulers" isDisabled>
              {t("gallery.menu.rulers")}
            </MenuItem>
            <MenuSeparator />
            <SubmenuTrigger>
              <MenuItem id="theme">{t("gallery.menu.theme")}</MenuItem>
              <Menu isSubmenu selectionMode="single" selectedKeys={[choice]}>
                <MenuSection title={t("gallery.menu.appearance")}>
                  <MenuItem id="system">{t("gallery.theme.system")}</MenuItem>
                  <MenuItem id="light">{t("gallery.theme.light")}</MenuItem>
                  <MenuItem id="dark">{t("gallery.theme.dark")}</MenuItem>
                </MenuSection>
              </Menu>
            </SubmenuTrigger>
          </Menu>
        </MenuTrigger>
      </Section>

      <Section id="gallery-dialogs" title={t("gallery.dialogs")}>
        <DialogTrigger>
          <Button>{t("gallery.dialog.open")}</Button>
          <Modal>
            <Dialog title={t("gallery.dialog.title")}>
              <p>{t("gallery.dialog.body")}</p>
              <DialogActions>
                <Button slot="close">{t("gallery.dialog.close")}</Button>
              </DialogActions>
            </Dialog>
          </Modal>
        </DialogTrigger>
        <Button
          onPress={() => {
            setAlertOpen(true);
          }}
        >
          {t("gallery.alert.open")}
        </Button>
        <AlertDialog
          isOpen={alertOpen}
          title={t("gallery.alert.title")}
          action={{
            label: t("gallery.alert.confirm"),
            onPress: () => {
              setAlertOpen(false);
            },
          }}
        >
          <p>{t("gallery.alert.body")}</p>
        </AlertDialog>
        <DialogTrigger>
          <Button>{t("gallery.popover.open")}</Button>
          <Popover>
            <Dialog title={t("gallery.popover.label")}>
              <p>{t("gallery.popover.body")}</p>
            </Dialog>
          </Popover>
        </DialogTrigger>
      </Section>

      <Section id="gallery-tabs" title={t("gallery.tabs")}>
        <Tabs>
          <TabList label={t("gallery.tabs.label")}>
            {tabs.map((tab) => (
              <Tab key={tab} id={tab} isDisabled={tab === "templates"}>
                {t(`gallery.tabs.${tab}`)}
              </Tab>
            ))}
          </TabList>
          {tabs.map((tab) => (
            <TabPanel key={tab} id={tab}>
              {t("gallery.tabs.panel", { tab: t(`gallery.tabs.${tab}`) })}
            </TabPanel>
          ))}
        </Tabs>
      </Section>

      <Section id="gallery-fields" title={t("gallery.fields")}>
        <Slider
          label={t("gallery.opacity")}
          defaultValue={0.8}
          maxValue={1}
          step={0.01}
          formatOptions={{ style: "percent" }}
        />
        <Slider
          label={t("gallery.opacity")}
          defaultValue={0.5}
          maxValue={1}
          step={0.01}
          isDisabled
        />
        <NumberField label={t("gallery.width")} defaultValue={1080} minValue={1} maxValue={8192} />
        <NumberField
          label={t("gallery.width")}
          defaultValue={0}
          isInvalid
          errorMessage={t("gallery.width.error")}
        />
        <NumberField label={t("gallery.width")} defaultValue={1080} isDisabled />
        <Select label={t("gallery.units")} placeholder={t("gallery.units.placeholder")}>
          <SelectItem id="px">{t("gallery.units.px")}</SelectItem>
          <SelectItem id="in">{t("gallery.units.in")}</SelectItem>
          <SelectItem id="cm">{t("gallery.units.cm")}</SelectItem>
        </Select>
        <Select label={t("gallery.units")} placeholder={t("gallery.units.placeholder")} isDisabled>
          <SelectItem id="px">{t("gallery.units.px")}</SelectItem>
        </Select>
      </Section>

      <Section id="gallery-toasts" title={t("gallery.toasts")}>
        <Button
          onPress={() => {
            toastQueue.add(
              { title: t("gallery.toast.title"), description: t("gallery.toast.description") },
              { timeout: TOAST_TIMEOUT_MS },
            );
          }}
        >
          {t("gallery.toast.show")}
        </Button>
      </Section>
    </main>
  );
}
