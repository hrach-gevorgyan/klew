/*****************************************************************************/
/* build_define_sdtm.sas - Builds the SDTM define.xml for submission,       */
/* via the SAS Clinical Standards Toolkit's own define.xml generator - not  */
/* something this study writes itself. Source metadata for the toolkit's   */
/* extract is docs/specs/tuv001_sdtm_spec_v1.0.xlsx.                       */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

%cst_registerstandard(_cststandard=CDISC-SDTM, _cststandardversion=3.2);

%definexml(
	_cstdefinemethod=extract,
	_cstsourcedatalibrary=sdtm,
	_cststandard=CDISC-SDTM,
	_cststandardversion=3.2,
	_cstoutputfile=submission/m5/datasets/tuv001/tabulations/sdtm/define.xml
);
