/*****************************************************************************/
/* build_define_adam.sas - Builds the ADaM define.xml for submission, via   */
/* the same toolkit as build_define_sdtm.sas. Source metadata is           */
/* docs/specs/tuv001_adam_spec_v1.0.xlsx.                                  */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";

%cst_registerstandard(_cststandard=CDISC-ADAM, _cststandardversion=1.3);

%definexml(
	_cstdefinemethod=extract,
	_cstsourcedatalibrary=adam,
	_cststandard=CDISC-ADAM,
	_cststandardversion=1.3,
	_cstoutputfile=submission/m5/datasets/tuv001/analysis/adam/datasets/define.xml
);
