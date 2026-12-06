//! A service call is a bounded, pure provider invocation authorized by an
//! exact reader/provider declaration and pair grant. Only the checked result
//! crosses that boundary; projection source rows never enter the reader.

use std::rc::Rc;

use navi_extensions::{
    Dependency, ExtError, Manifest, Permission, PrivateDatabase, Scope, ServiceCall, ServiceSpec,
};
use nsh_core::prelude::*;
use serde_json::Value;

use super::{Activity, Extension, audit, disable, get, host, private_data, revision};

/// Both sides declare the same complete service contract, including its
/// source projection, rather than merely agreeing on an identifier.
pub(super) fn available(dependency: &Dependency, provider: &Extension) -> bool {
    dependency.services.is_empty()
        || (provider.granted.contains(&Permission::PublishServices)
            && dependency
                .services
                .iter()
                .all(|service| provider.manifest().services.contains(service)))
}

#[derive(Clone, PartialEq)]
pub(super) struct ProviderSnapshot {
    id: String,
    version: String,
    revision: (u64, u64),
    grants: Vec<Permission>,
    specs: Vec<ServiceSpec>,
    database: Option<Rc<PrivateDatabase>>,
}

impl ProviderSnapshot {
    fn capture(dependency: &Dependency) -> Result<Self, String> {
        let provider = get(&dependency.provider)
            .filter(|ext| ext.enabled && ext.ready && available(dependency, ext))
            .ok_or("Service provider is unavailable")?;
        let manifest = provider.manifest();
        let database = if dependency.services.iter().any(|spec| spec.source.is_some()) {
            let schema = manifest
                .private_data
                .as_ref()
                .ok_or("Service source schema is absent")?;
            Some(Rc::new(private_data::load(&manifest.id, schema)?))
        } else {
            None
        };
        Ok(Self {
            id: manifest.id.clone(),
            version: manifest.version.clone(),
            revision: revision(&manifest.id),
            grants: provider.granted.clone(),
            specs: dependency.services.clone(),
            database,
        })
    }

    fn same_provider(&self) -> bool {
        get(&self.id).is_some_and(|ext| {
            ext.enabled
                && ext.ready
                && revision(&self.id) == self.revision
                && ext.granted == self.grants
                && ext.manifest().version == self.version
                && self
                    .specs
                    .iter()
                    .all(|spec| ext.manifest().services.contains(spec))
        })
    }
}

/// Track durable provider data publication as well as lifecycle changes.
/// Accepted reader output stays bound to this exact immutable provider
/// snapshot, including data not exposed in the projected JS request.
pub(super) fn snapshot(manifest: &Manifest) -> Result<Vec<ProviderSnapshot>, String> {
    if manifest
        .dependencies
        .iter()
        .any(|dep| !dep.services.is_empty())
    {
        global::<Activity>().with(|_| ());
    }
    manifest
        .dependencies
        .iter()
        .filter(|dependency| !dependency.services.is_empty())
        .map(ProviderSnapshot::capture)
        .collect()
}

pub(super) async fn run(
    call: ServiceCall,
    reader: &Manifest,
    scope: &Scope,
    providers: &[ProviderSnapshot],
    shared_grants: &[String],
) -> Result<Value, String> {
    let expected = call.check(reader, scope)?;
    let provider = providers
        .iter()
        .find(|provider| {
            provider.id == call.provider
                && provider.specs.contains(expected)
                && shared_grants.contains(&provider.id)
        })
        .ok_or("Service call has no current approved provider")?;
    if !provider.same_provider() {
        return Err("Service provider changed".into());
    }
    let database = expected.source.as_ref().and(provider.database.as_deref());
    let source = expected.source_projection(database, &call.input)?;
    let reply = host()
        .run_service(
            &reader.id,
            call.clone(),
            scope.clone(),
            source,
            &provider.grants,
            shared_grants,
        )
        .await;
    let result = match reply {
        Some(Ok(value)) => {
            if provider.same_provider() {
                audit(&provider.id, "service-ran");
            }
            value
        }
        Some(Err(ExtError::Disabled)) => {
            // The provider owns service execution failures. Never disable a
            // replacement package on the basis of an obsolete invocation.
            if provider.same_provider() {
                let _ = disable(&provider.id);
                audit(&provider.id, "runtime-disabled");
            }
            return Err("Service provider is disabled".into());
        }
        Some(Err(error)) => {
            // Reader/permission/contract rejection does not execute the
            // provider; its audit records actual failed evaluations only.
            if matches!(
                &error,
                ExtError::Timeout
                    | ExtError::OutOfMemory
                    | ExtError::StackOverflow
                    | ExtError::Script(_)
                    | ExtError::InvalidOutput(_)
            ) && provider.same_provider()
            {
                audit(&provider.id, "service-failed");
            }
            return Err(error.to_string());
        }
        None => return Err("Extension host stopped".into()),
    };
    if result.provider != call.provider
        || result.service != call.service
        || result.version != call.version
        || result.input != call.input
    {
        return Err("Service response does not match its request".into());
    }
    serde_json::to_value(result).map_err(|error| error.to_string())
}
