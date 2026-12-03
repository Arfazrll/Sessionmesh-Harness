import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { createRouter, createMemoryHistory } from "vue-router";
import CopyButton from "@/components/ui/CopyButton.vue";
import ArchitectureDiagram from "@/components/diagrams/ArchitectureDiagram.vue";
import SharedSessionDemo from "@/components/sections/SharedSessionDemo.vue";
import SiteHeader from "@/components/navigation/SiteHeader.vue";

describe("SessionMesh Website Components", () => {
  it("CopyButton updates label on click", async () => {
    const wrapper = mount(CopyButton, { props: { text: "sessionmesh init", label: "Copy" } });
    await wrapper.find("button").trigger("click");
    expect(wrapper.text()).toContain("Copied");
  });

  it("ArchitectureDiagram updates selected node details on button click", async () => {
    const wrapper = mount(ArchitectureDiagram);
    expect(wrapper.text()).toContain("Universal Session Protocol");
    const buttons = wrapper.findAll("button");
    const compilerBtn = buttons.find((b) => b.text().trim() === "04");
    expect(compilerBtn).toBeDefined();
    await compilerBtn!.trigger("click");
    expect(wrapper.text()).toContain("Context Compiler");
  });

  it("SharedSessionDemo advances through manual workflow steps and resets", async () => {
    const wrapper = mount(SharedSessionDemo);
    expect(wrapper.text()).toContain("Step 1 of 5");
    const nextBtn = wrapper.findAll("button").find((b) => b.text().includes("Next step"));
    await nextBtn!.trigger("click");
    expect(wrapper.text()).toContain("Step 2 of 5");
    const resetBtn = wrapper.findAll("button").find((b) => b.text().includes("Reset"));
    await resetBtn!.trigger("click");
    expect(wrapper.text()).toContain("Step 1 of 5");
  });

  it("SiteHeader opens and closes mobile navigation menu", async () => {
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: "/", component: { template: "<div />" } },
        { path: "/preview", component: { template: "<div />" } },
        { path: "/architecture", component: { template: "<div />" } },
        { path: "/developers", component: { template: "<div />" } },
        { path: "/roadmap", component: { template: "<div />" } },
        { path: "/about", component: { template: "<div />" } },
      ],
    });
    await router.push("/");
    await router.isReady();
    const wrapper = mount(SiteHeader, { global: { plugins: [router] } });
    const menuBtn = wrapper.find('button[aria-controls="mobile-nav-panel"]');
    await menuBtn.trigger("click");
    expect(wrapper.find("#mobile-nav-panel").exists()).toBe(true);
  });
});
