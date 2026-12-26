//! The packages of Windows that are installed for whoever is signed in.
use crate::games::Package;
use std::path::PathBuf;
use windows::Management::Deployment::PackageManager;
use windows::core::{HSTRING, Result};

/// So many are looked at.
const MOST: usize = 3_000;

fn one(package: &windows::ApplicationModel::Package) -> Result<Package> {
    let id = package.Id()?;
    Ok(Package {
        family: id.FamilyName()?.to_string_lossy(),
        name: package.DisplayName().unwrap_or_default().to_string_lossy(),
        folder: PathBuf::from(package.InstalledPath()?.to_string_lossy()),
    })
}

/// Without those that only other packages need. It can take a while.
pub fn all() -> Vec<Package> {
    let all = || -> Result<Vec<Package>> {
        // No name stands for whoever runs this, and asks for no more rights.
        let found = PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())?;
        let own = found.into_iter().take(MOST);
        let own = own.filter(|package| !package.IsFramework().unwrap_or(false));
        Ok(own.filter_map(|package| one(&package).ok()).collect())
    };
    all().unwrap_or_default()
}
