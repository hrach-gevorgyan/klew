/* Near-miss: the same shape, and the file is here. An include that resolves
   is nobody's finding.

   The other near-misses live in the paths themselves and belong to TRACE002,
   which owns every route out of the study: an absolute path, a UNC share, a
   drive letter, a `..` climbing out, and a path built from a macro variable
   whose value Klew cannot know. */
%include "macros/m_derive_flags.sas";
%include "&root/macros/site_standard.sas";

data adam.adsl;
   set sdtm.dm;
   %derive_flags(inds=sdtm.dm);
run;
