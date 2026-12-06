use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

use freya::prelude::*;
use oneclient_content::packages::ContentType;

use crate::components::{CopyStatus, PackageEntry};
use crate::hooks::{
    bundle_overrides_map, bundles_with_status_items, cluster_content_items, modpack_sources_map,
    stale_hashes, use_bisect, use_bundle_overrides, use_bundles_with_status, use_cluster_content,
    use_modpack_sources, use_mods_folder_sync, use_package_updates, use_shadowed_mods,
};
use crate::i18n::t;
use crate::layout::cluster_content;

use super::cluster_not_found;
use super::package_manager::{
    PackageManager, bundle_categories, bundle_packages, use_content_meta,
};
use crate::hooks::use_cluster;

#[derive(PartialEq)]
pub struct ClusterMods {
    pub cluster_id: i64,
}

impl Component for ClusterMods {
    fn render(&self) -> impl IntoElement {
        let content = use_cluster_content(self.cluster_id, ContentType::Mod);
        let bundles = use_bundles_with_status(self.cluster_id);
        let overrides = use_bundle_overrides(self.cluster_id);
        let updates = use_package_updates(self.cluster_id);
        let sources = use_modpack_sources(self.cluster_id);
        let shadowed = use_shadowed_mods(self.cluster_id);
        let bisect = use_bisect(self.cluster_id);
        let bundle_items = bundles_with_status_items(&bundles);
        let content_items = cluster_content_items(&content);
        let meta = use_content_meta(&content_items, &bundle_items, ContentType::Mod);

        let Some(cluster) = use_cluster(self.cluster_id) else {
            return cluster_not_found();
        };

        let all_categories = bundle_categories(&bundle_items);
        let mut items = bundle_packages(
            content_items,
            &bundle_items,
            &bundle_overrides_map(&overrides),
            &meta,
            &stale_hashes(&updates),
            ContentType::Mod,
        );
        let sources = modpack_sources_map(&sources);
        let skipped: HashSet<&String> = shadowed.copies.values().flatten().collect();
        for item in &mut items {
            item.locked = bisect.is_some();
            item.modpack = item
                .hash
                .as_ref()
                .and_then(|hash| sources.get(hash).cloned());
            let Some(hash) = &item.hash else {
                continue;
            };
            item.copy_status = skipped.contains(hash).then_some(CopyStatus::Skipped);
            item.bisect_role = bisect.as_ref().and_then(|status| status.role_of(hash));
        }
        let present: HashSet<&String> =
            items.iter().filter_map(|item| item.hash.as_ref()).collect();
        let ignored: HashSet<String> = shadowed
            .copies
            .iter()
            .filter(|(used, _)| present.contains(used))
            .flat_map(|(_, hashes)| hashes.iter().cloned())
            .collect();
        let (copies, mut items): (Vec<_>, Vec<_>) = items.into_iter().partition(|item| {
            item.hash
                .as_ref()
                .is_some_and(|hash| ignored.contains(hash))
        });
        for item in &mut items {
            if let Some(hashes) = item
                .hash
                .as_ref()
                .and_then(|hash| shadowed.copies.get(hash))
            {
                item.copies = copies
                    .iter()
                    .filter(|copy| copy.hash.as_ref().is_some_and(|hash| hashes.contains(hash)))
                    .cloned()
                    .collect();
            }
        }
        fold_duplicates(&mut items);

        cluster_content()
            .child(ModsFolderSync {
                cluster_id: self.cluster_id,
                folder: oneclient_common::paths::cluster_mods_dir(&cluster.folder_name).ok(),
            })
            .child(
                PackageManager::new(
                    t("oneclient.cluster.mods.title"),
                    t("oneclient.cluster.package_manager.noun.mod.other"),
                    "mod",
                    ContentType::Mod,
                    self.cluster_id,
                    items,
                    all_categories,
                )
                .bisecting(bisect.is_some())
                .into_element(),
            )
            .into_element()
    }
}

#[derive(PartialEq)]
struct ModsFolderSync {
    cluster_id: i64,
    folder: Option<PathBuf>,
}

impl Component for ModsFolderSync {
    fn render(&self) -> impl IntoElement {
        use_mods_folder_sync(self.cluster_id, self.folder.clone());
        rect()
    }

    fn render_key(&self) -> DiffKey {
        let mut hasher = DefaultHasher::new();
        (self.cluster_id, &self.folder).hash(&mut hasher);
        DiffKey::U64(hasher.finish())
    }
}

/// Groups bundled copies of the same mod under the row that owns it.
///
/// The previous version rescanned the whole list once per owner and lowercased
/// two fields per comparison, so a cluster with 300 bundled mods did roughly
/// 70,000 `String` allocations per render — on every re-render of the page.
/// Grouping by identity once makes it a single pass and preserves row order: a
/// copy is moved only when an owner with the same identity exists, and a row
/// nobody claims keeps its place.
fn fold_duplicates(items: &mut Vec<PackageEntry>) {
    let identity = |item: &PackageEntry| {
        (!item.author.is_empty()).then(|| (item.name.to_lowercase(), item.author.to_lowercase()))
    };

    // Every bundled row that could be folded, by the identity it shares
    let mut grouped: HashMap<(String, String), Vec<usize>> = HashMap::new();
    for (index, item) in items.iter().enumerate() {
        if !item.in_bundle() || !item.copies.is_empty() {
            continue;
        }
        if let Some(key) = identity(item) {
            grouped.entry(key).or_default().push(index);
        }
    }
    if grouped.is_empty() {
        return;
    }

    // Owners keep their order; copies attach to the first owner of their identity
    let mut folded = HashSet::new();
    for index in 0..items.len() {
        if items[index].in_bundle() {
            continue;
        }
        let Some(own) = identity(&items[index]) else {
            continue;
        };
        let Some(copies) = grouped.get_mut(&own) else {
            continue;
        };
        for &copy in copies.iter() {
            folded.insert(copy);
            let copy = items[copy].clone();
            items[index].copies.push(copy);
        }
        copies.clear();
    }

    // Rows no owner claimed stay visible; only genuinely folded ones leave
    let mut index = 0;
    items.retain(|_| {
        index += 1;
        !folded.contains(&(index - 1))
    });
}

#[cfg(test)]
mod tests {
    use oneclient_content::packages::ProviderId;

    use super::*;

    fn row(name: &str, author: &str, bundled: bool) -> PackageEntry {
        PackageEntry {
            package_id: format!("{name}-{bundled}"),
            bundle_name: bundled.then(|| "pack".to_string()),
            provider: ProviderId::Modrinth,
            github_hosted: false,
            github_url: None,
            name: name.to_string(),
            file_name: format!("{name}.jar"),
            cluster_file_name: format!("{name}.jar"),
            author: author.to_string(),
            version: None,
            description: String::new(),
            icon_url: None,
            size: 1,
            categories: Vec::new(),
            enabled: true,
            installed: true,
            hash: None,
            manifest_default: false,
            hidden: false,
            opted_in: true,
            advanced: false,
            deleted: false,
            update_available: false,
            copy_status: None,
            copies: Vec::new(),
            seen_status: SeenStatus::Seen,
            essential: None,
            bisect_role: None,
            locked: false,
            modpack: None,
            added_at: None,
            published_at: None,
        }
    }

    #[test]
    fn bundled_copies_fold_into_the_owner() {
        let mut items = vec![
            row("Sodium", "jellysquid", false),
            row("Sodium", "jellysquid", true),
            row("Sodium", "jellysquid", true),
            row("Lithium", "jellysquid", false),
        ];

        fold_duplicates(&mut items);

        assert_eq!(items.len(), 2, "both bundled copies are folded away");
        assert_eq!(items[0].name, "Sodium");
        assert_eq!(items[0].copies.len(), 2, "and land on the owner");
        assert_eq!(items[1].name, "Lithium");
        assert!(items[1].copies.is_empty());
    }

    #[test]
    fn a_bundled_row_with_no_owner_is_kept() {
        // Nothing must silently disappear from the user's mod list
        let mut items = vec![row("Sodium", "jellysquid", false), row("Orphan", "nobody", true)];

        fold_duplicates(&mut items);

        assert_eq!(items.len(), 2);
        assert_eq!(items[1].name, "Orphan");
    }

    #[test]
    fn rows_without_an_author_are_never_folded() {
        let mut items = vec![row("Adhoc", "", false), row("Adhoc", "", true)];

        fold_duplicates(&mut items);

        assert_eq!(items.len(), 2, "with no author there is nothing to group by");
    }

    #[test]
    fn identity_is_case_insensitive() {
        let mut items = vec![
            row("Sodium", "JellySquid", false),
            row("sodium", "jellysquid", true),
        ];

        fold_duplicates(&mut items);

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].copies.len(), 1);
    }
}
